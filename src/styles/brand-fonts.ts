/**
 * Registers the Kickbase fonts if their files exist locally. They are licensed
 * and therefore not part of the repository; without them the fallbacks from
 * `--font-display` and `--font-ui` apply. See src/assets/branding/README.md.
 */
const FONTS: Record<string, { family: string; weight: string }> = {
  "KBPitch-Still": { family: "KB Pitch", weight: "400" },
  KB_volksans_Light: { family: "KB Volksans", weight: "300" },
  KB_volksans_Regular: { family: "KB Volksans", weight: "400" },
  KB_volksans_SemiBold: { family: "KB Volksans", weight: "600" },
  KB_volksans_Bold: { family: "KB Volksans", weight: "700" },
  KB_volksans_Black: { family: "KB Volksans", weight: "900" },
};

const files = import.meta.glob("../assets/fonts/*.woff2", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

export function registerBrandFonts() {
  for (const [path, url] of Object.entries(files)) {
    const font = FONTS[path.replace(/^.*\/|\.woff2$/g, "")];
    if (font) document.fonts.add(new FontFace(font.family, `url("${url}") format("woff2")`, { weight: font.weight, display: "swap" }));
  }
}
