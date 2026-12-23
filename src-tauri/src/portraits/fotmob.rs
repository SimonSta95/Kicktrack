//! FotMob access: finds the matching player and downloads the portrait.

use std::{
    collections::{HashMap, HashSet},
    fs,
    time::Duration,
};

use reqwest::header;
use serde_json::Value;

use crate::{
    db::{KickTrackDatabase, PortraitPlayer},
    kickbase::{error::CommandError, json::as_text, validation::api_id},
};

const FOTMOB_SEARCH_URL: &str = "https://apigw.fotmob.com/searchapi/suggest";
const FOTMOB_IMAGE_BASE: &str = "https://images.fotmob.com/image_resources/playerimages";

#[derive(Debug, Clone)]
struct FotMobCandidate {
    id: String,
    name: String,
    team: String,
    position: String,
    shirt_number: String,
}

pub fn client() -> Result<reqwest::Client, CommandError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::limited(4))
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/124 Safari/537.36",
        )
        .default_headers({
            let mut headers = header::HeaderMap::new();
            headers.insert(
                header::ACCEPT,
                header::HeaderValue::from_static("application/json,text/plain,*/*"),
            );
            headers.insert(
                header::ACCEPT_LANGUAGE,
                header::HeaderValue::from_static("de-DE,de;q=0.9,en;q=0.7"),
            );
            headers.insert(
                header::REFERER,
                header::HeaderValue::from_static("https://www.fotmob.com/"),
            );
            headers
        })
        .build()
        .map_err(|_| {
            CommandError::internal("Der Portrait-Resolver konnte nicht initialisiert werden.")
        })
}

/// Loads the portrait, after a search if the FotMob player is still unknown.
/// The error text is shown to the user as the reason.
pub async fn resolve(
    client: &reqwest::Client,
    player: PortraitPlayer,
) -> Result<PortraitPlayer, String> {
    match player.fotmob_id.clone() {
        Some(fotmob_id) => download(client, player, &fotmob_id).await,
        None => search(client, player).await,
    }
}

async fn search(
    client: &reqwest::Client,
    mut player: PortraitPlayer,
) -> Result<PortraitPlayer, String> {
    let search_name = player
        .full_name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(&player.display_name)
        .trim()
        .to_string();
    if search_name.is_empty() {
        return Err("Spielername fehlt".to_owned());
    }

    let response = client
        .get(FOTMOB_SEARCH_URL)
        .query(&[("term", search_name.as_str()), ("lang", "en")])
        .send()
        .await
        .map_err(|_| "FotMob-Suche nicht erreichbar".to_owned())?;
    if !response.status().is_success() {
        return Err(format!("FotMob-Suche HTTP {}", response.status().as_u16()));
    }
    let payload: Value = response
        .json()
        .await
        .map_err(|_| "FotMob-Suche lieferte ungültiges JSON".to_owned())?;
    let candidates = extract_candidates(&payload);
    if candidates.is_empty() {
        return Err("Kein FotMob-Spielertreffer".to_owned());
    }

    let mut ranked: Vec<(i64, String, FotMobCandidate)> = candidates
        .into_iter()
        .map(|candidate| {
            let (score, reason) = candidate_score(&player, &candidate);
            (score, reason, candidate)
        })
        .collect();
    ranked.sort_by_key(|candidate| std::cmp::Reverse(candidate.0));
    let (score, mut reason, best) = ranked[0].clone();
    let runner_up = ranked.get(1).map(|row| row.0).unwrap_or(-1);
    let unambiguous = ranked.len() == 1 || score - runner_up >= 8;
    let surname_collision = surname_club_collision(&player, &best, &ranked);

    player.fotmob_id = Some(best.id.clone());
    player.portrait_url = Some(format!("{FOTMOB_IMAGE_BASE}/{}.png", best.id));
    player.portrait_confidence = Some(score);
    player.candidate_name = some_text(best.name);
    player.candidate_team = some_text(best.team);
    player.candidate_position = some_text(best.position);
    player.candidate_shirt_number = some_text(best.shirt_number);

    if surname_collision {
        reason.push_str(" · gleicher Nachname mehrfach im selben Verein");
    } else if score >= 78 && !unambiguous {
        reason.push_str(" · mehrere ähnlich starke Treffer");
    }
    player.portrait_reason = Some(reason);

    if score >= 78 && unambiguous && !surname_collision {
        download(client, player, &best.id).await
    } else {
        player.portrait_state = "NEEDS_REVIEW".into();
        player.portrait_path = None;
        Ok(player)
    }
}

pub async fn download(
    client: &reqwest::Client,
    mut player: PortraitPlayer,
    fotmob_id: &str,
) -> Result<PortraitPlayer, String> {
    let url = player
        .portrait_url
        .clone()
        .filter(|url| url.starts_with(FOTMOB_IMAGE_BASE))
        .unwrap_or_else(|| format!("{FOTMOB_IMAGE_BASE}/{fotmob_id}.png"));
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|_| "FotMob-Portrait konnte nicht geladen werden".to_owned())?;
    if response.status().as_u16() == 404 {
        return Err("FotMob-Portrait nicht vorhanden".to_owned());
    }
    if !response.status().is_success() {
        return Err(format!("Portrait HTTP {}", response.status().as_u16()));
    }
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "Portrait konnte nicht gelesen werden".to_owned())?;
    if !content_type.contains("image") && !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err("FotMob-Antwort war kein Bild".to_owned());
    }
    let destination = {
        let db = KickTrackDatabase::open_default().map_err(|error| error.message)?;
        db.portrait_cache_path(&player.player_id)
            .map_err(|error| error.message)?
    };
    fs::write(&destination, &bytes)
        .map_err(|_| "Portrait konnte nicht lokal gespeichert werden".to_owned())?;
    player.fotmob_id = Some(fotmob_id.to_string());
    player.portrait_url = Some(url);
    player.portrait_path = Some(destination.to_string_lossy().to_string());
    player.portrait_state = "CACHED".into();
    if player.portrait_reason.is_none() {
        player.portrait_reason = Some("Vorhandenes FotMob-Mapping".into());
    }
    Ok(player)
}

/// A single name is too ambiguous for a search.
pub fn needs_full_name(player: &PortraitPlayer) -> bool {
    let full = player.full_name.as_deref().unwrap_or(&player.display_name);
    normalize(full).split_whitespace().count() <= 1
}

fn extract_candidates(payload: &Value) -> Vec<FotMobCandidate> {
    let mut found = Vec::new();
    if let Some(groups) = payload.get("squadMemberSuggest").and_then(Value::as_array) {
        for group in groups {
            if let Some(options) = group.get("options").and_then(Value::as_array) {
                for option in options {
                    if let Some(candidate) = candidate_from_option(option) {
                        found.push(candidate);
                    }
                }
            }
        }
    }
    walk_candidates(payload, "", &mut found);
    // The id becomes part of the image address, so only plain ids are accepted.
    found.retain(|candidate| api_id(&candidate.id, "FotMob-ID").is_ok());
    let mut unique = HashMap::new();
    for candidate in found {
        unique.entry(candidate.id.clone()).or_insert(candidate);
    }
    unique.into_values().collect()
}

fn candidate_from_option(option: &Value) -> Option<FotMobCandidate> {
    let payload = option.get("payload")?.as_object()?;
    let id = as_text(payload.get("id")?)?;
    let text = option.get("text").and_then(Value::as_str).unwrap_or("");
    let name = text.split('|').next().unwrap_or("").trim().to_string();
    if name.is_empty() {
        return None;
    }
    Some(FotMobCandidate {
        id,
        name,
        team: payload
            .get("teamName")
            .and_then(as_text)
            .unwrap_or_default(),
        position: payload
            .get("position")
            .or_else(|| payload.get("positionName"))
            .or_else(|| payload.get("role"))
            .and_then(as_text)
            .unwrap_or_default(),
        shirt_number: payload
            .get("shirtNumber")
            .or_else(|| payload.get("jerseyNumber"))
            .or_else(|| payload.get("number"))
            .and_then(as_text)
            .unwrap_or_default(),
    })
}

fn walk_candidates(node: &Value, inherited_type: &str, found: &mut Vec<FotMobCandidate>) {
    match node {
        Value::Array(items) => {
            for item in items {
                walk_candidates(item, inherited_type, found);
            }
        }
        Value::Object(map) => {
            let result_type = ["type", "resultType", "category"]
                .iter()
                .find_map(|key| map.get(*key).and_then(Value::as_str))
                .unwrap_or(inherited_type)
                .to_ascii_lowercase();
            let id = ["id", "playerId", "player_id", "entityId"]
                .iter()
                .find_map(|key| map.get(*key).and_then(as_text));
            let name = ["name", "title", "playerName"]
                .iter()
                .find_map(|key| map.get(*key).and_then(Value::as_str))
                .map(str::to_string);
            let looks_player = result_type.contains("player")
                || map.contains_key("playerId")
                || map.contains_key("player_id");
            if looks_player {
                if let (Some(id), Some(name)) = (id, name) {
                    found.push(FotMobCandidate {
                        id,
                        name,
                        team: ["teamName", "team", "subtitle", "secondaryText"]
                            .iter()
                            .find_map(|key| map.get(*key).and_then(value_or_object_name))
                            .unwrap_or_default(),
                        position: ["position", "positionName", "role"]
                            .iter()
                            .find_map(|key| map.get(*key).and_then(as_text))
                            .unwrap_or_default(),
                        shirt_number: ["shirtNumber", "jerseyNumber", "number"]
                            .iter()
                            .find_map(|key| map.get(*key).and_then(as_text))
                            .unwrap_or_default(),
                    });
                }
            }
            for (key, value) in map {
                if value.is_object() || value.is_array() {
                    walk_candidates(
                        value,
                        if key.to_ascii_lowercase().contains("player") {
                            "player"
                        } else {
                            &result_type
                        },
                        found,
                    );
                }
            }
        }
        _ => {}
    }
}

fn candidate_score(player: &PortraitPlayer, candidate: &FotMobCandidate) -> (i64, String) {
    let full = player.full_name.as_deref().unwrap_or(&player.display_name);
    let short = &player.display_name;
    let expected_full = normalize(full);
    let expected_short = normalize(short);
    let candidate_name = normalize(&candidate.name);
    let mut score = 0;
    let mut reasons = Vec::new();
    if !candidate_name.is_empty() && candidate_name == expected_full {
        score += 80;
        reasons.push("Name exakt");
    } else if !candidate_name.is_empty() && candidate_name == expected_short {
        score += 72;
        reasons.push("Kurzname exakt");
    } else {
        let expected = tokens(full)
            .into_iter()
            .chain(tokens(short))
            .collect::<HashSet<_>>();
        let short_tokens = tokens(short);
        let candidate_tokens = tokens(&candidate.name);
        let short_token_match = short_tokens.len() == 1
            && short_tokens
                .iter()
                .next()
                .map(|token| candidate_tokens.contains(token))
                .unwrap_or(false);
        let suffix_match = !expected_short.is_empty()
            && (candidate_name == expected_short
                || candidate_name.ends_with(&format!(" {expected_short}")));
        if short_token_match || suffix_match {
            score += 68;
            reasons.push("Nachname/Kurzname exakt");
        } else if !expected.is_empty() && !candidate_tokens.is_empty() {
            let overlap = expected.intersection(&candidate_tokens).count() as f64
                / expected.len().max(candidate_tokens.len()) as f64;
            if overlap >= 0.99 {
                score += 68;
                reasons.push("Name vollständig");
            } else if overlap >= 0.66 {
                score += 50;
                reasons.push("Name sehr ähnlich");
            } else if overlap >= 0.5 {
                score += 35;
                reasons.push("Name ähnlich");
            }
        }
    }
    if let Some(club) = player.club_name.as_deref() {
        let club_norm = normalize(club);
        let team_norm = normalize(&candidate.team);
        if !club_norm.is_empty() && club_norm == team_norm {
            score += 22;
            reasons.push("Verein exakt");
        } else if !tokens(club).is_disjoint(&tokens(&candidate.team)) {
            score += 12;
            reasons.push("Verein ähnlich");
        }
    }
    (
        score.min(100),
        if reasons.is_empty() {
            "kein sicherer Match".into()
        } else {
            reasons.join(" · ")
        },
    )
}

fn surname_club_collision(
    player: &PortraitPlayer,
    best: &FotMobCandidate,
    ranked: &[(i64, String, FotMobCandidate)],
) -> bool {
    let short = tokens(&player.display_name);
    if short.len() != 1 {
        return false;
    }
    let token = short.iter().next().unwrap();
    let best_team = normalize(&best.team);
    if best_team.is_empty() {
        return false;
    }
    ranked
        .iter()
        .filter(|(_, _, candidate)| {
            tokens(&candidate.name).contains(token) && {
                let team = normalize(&candidate.team);
                team == best_team || !tokens(&candidate.team).is_disjoint(&tokens(&best.team))
            }
        })
        .count()
        >= 2
}

fn normalize(value: &str) -> String {
    let mut out = String::new();
    for ch in value.trim().to_lowercase().chars() {
        match ch {
            'ä' | 'á' | 'à' | 'â' | 'ã' | 'å' => out.push('a'),
            'ö' | 'ó' | 'ò' | 'ô' | 'õ' | 'ø' => out.push('o'),
            'ü' | 'ú' | 'ù' | 'û' => out.push('u'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            'ß' => out.push_str("ss"),
            c if c.is_ascii_alphanumeric() => out.push(c),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tokens(value: &str) -> HashSet<String> {
    normalize(value)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn some_text(value: String) -> Option<String> {
    (!value.trim().is_empty()).then_some(value)
}

fn value_or_object_name(value: &Value) -> Option<String> {
    if let Some(value) = as_text(value) {
        return Some(value);
    }
    value
        .as_object()
        .and_then(|map| map.get("name").or_else(|| map.get("title")))
        .and_then(as_text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn player(display_name: &str, full_name: &str, club: &str) -> PortraitPlayer {
        PortraitPlayer {
            player_id: "1".into(),
            display_name: display_name.into(),
            full_name: Some(full_name.into()),
            club_name: Some(club.into()),
            fotmob_id: None,
            portrait_url: None,
            portrait_path: None,
            portrait_state: "MISSING".into(),
            portrait_confidence: None,
            portrait_reason: None,
            candidate_name: None,
            candidate_team: None,
            candidate_position: None,
            candidate_shirt_number: None,
        }
    }

    #[test]
    fn reads_suggestions_and_ignores_unusable_ids() {
        let candidates = extract_candidates(&json!({ "squadMemberSuggest": [{ "options": [
            { "text": "Tim Kleindienst|42", "payload": { "id": "42", "teamName": "Gladbach" } },
            { "text": "Falle|1", "payload": { "id": "../x", "teamName": "Gladbach" } }
        ]}]}));
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].name, "Tim Kleindienst");
    }

    #[test]
    fn name_and_club_decide_the_score() {
        let candidate = |name: &str, team: &str| FotMobCandidate {
            id: "1".into(),
            name: name.into(),
            team: team.into(),
            position: String::new(),
            shirt_number: String::new(),
        };
        let player = player("Müller", "Florian Müller", "SC Freiburg");
        let score = |name, team| candidate_score(&player, &candidate(name, team)).0;
        assert_eq!(score("Florian Muller", "Freiburg"), 92);
        assert_eq!(score("Florian Müller", "SC Freiburg"), 100);
        assert!(score("Thomas Müller", "FC Bayern") < 78);
    }

    #[test]
    fn single_names_need_the_full_name_first() {
        assert!(needs_full_name(&player("Tah", "Tah", "FC Bayern")));
        assert!(!needs_full_name(&player(
            "Tah",
            "Jonathan Tah",
            "FC Bayern"
        )));
    }
}
