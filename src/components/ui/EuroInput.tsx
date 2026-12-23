import { useLayoutEffect, useRef, type InputHTMLAttributes } from "react";
import { caretAfterDigits, groupWhileTyping } from "@/lib/euro-input";

type Props = Omit<InputHTMLAttributes<HTMLInputElement>, "value" | "onChange" | "inputMode"> & {
  value: string;
  onValueChange: (value: string) => void;
};

/** Text field for whole euro amounts that shows thousands separators while typing. */
export function EuroInput({ value, onValueChange, ...props }: Props) {
  const inputRef = useRef<HTMLInputElement>(null);
  const digitsAfterCaret = useRef<number | null>(null);

  // The new separators move the text, so the caret is put back to its digit.
  useLayoutEffect(() => {
    if (digitsAfterCaret.current == null) return;
    const caret = caretAfterDigits(value, digitsAfterCaret.current);
    digitsAfterCaret.current = null;
    inputRef.current?.setSelectionRange(caret, caret);
  });

  return (
    <input
      {...props}
      ref={inputRef}
      inputMode="numeric"
      autoComplete="off"
      value={value}
      onChange={(event) => {
        const { value: typed, selectionStart } = event.target;
        const grouped = groupWhileTyping(typed, value);
        if (grouped !== typed) {
          digitsAfterCaret.current = typed.slice(selectionStart ?? typed.length).replace(/\D/g, "").length;
        }
        onValueChange(grouped);
      }}
    />
  );
}
