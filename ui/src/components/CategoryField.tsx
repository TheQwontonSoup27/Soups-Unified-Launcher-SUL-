import { useId, useState } from "react";

/** A field to type a category in, which suggests the `known` ones. It is emptied when `onEnter` could use what was typed. */
export function CategoryField({ label, button, known, onEnter }: { label: string; button: string; known: string[]; onEnter: (text: string) => boolean | Promise<boolean> }) {
  const [text, setText] = useState("");
  const list = useId();
  return (
    <form
      className="row"
      onSubmit={(e) => {
        e.preventDefault();
        void Promise.resolve(onEnter(text)).then((used) => used && setText(""));
      }}
    >
      <label className="field">
        <span>{label}</span>
        <input type="text" value={text} list={list} onChange={(e) => setText(e.target.value)} />
      </label>
      <datalist id={list}>
        {known.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
      <button type="submit" className="btn">
        {button}
      </button>
    </form>
  );
}
