import { useId, useState, type ReactNode } from "react";

/**
 * A button in the head of a page, and what it opens below the buttons, as wide as the page. Closed, it takes no room. `label` is on
 * the button and can carry a number; `title` says what is opened. `whileClosed` stands before the button until it is pressed.
 */
export function Drawer({ label, title, whileClosed, children }: { label: string; title: string; whileClosed?: ReactNode; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <>
      {!open && whileClosed}
      <button type="button" className="btn btn-ghost" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
        {label}
      </button>
      {open && (
        <section className="drawer managed" id={id} aria-label={title}>
          <h3>{title}</h3>
          {children}
        </section>
      )}
    </>
  );
}
