import { useState } from "react";
import type { Comp } from "./types";

/** One unit per line: `Unit name: item, item, item`. */
function unitsToText(comp: Comp): string {
  return comp.units
    .map((u) => (u.items.length ? `${u.name}: ${u.items.join(", ")}` : u.name))
    .join("\n");
}

function textToUnits(text: string): Comp["units"] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const [name, items = ""] = line.split(":");
      return {
        name: name.trim(),
        items: items
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean),
      };
    });
}

interface Props {
  comp: Comp;
  onSave: (comp: Comp) => void;
  onCancel: () => void;
}

export default function CompEditor({ comp, onSave, onCancel }: Props) {
  const [name, setName] = useState(comp.name);
  const [difficulty, setDifficulty] = useState(comp.difficulty);
  const [plan, setPlan] = useState(comp.plan);
  const [traits, setTraits] = useState(comp.traits.join(", "));
  const [units, setUnits] = useState(unitsToText(comp));
  const [notes, setNotes] = useState(comp.notes);

  return (
    <form
      className="editor"
      onSubmit={(e) => {
        e.preventDefault();
        onSave({
          ...comp,
          name: name.trim() || "Untitled comp",
          difficulty,
          plan: plan.trim(),
          traits: traits
            .split(",")
            .map((s) => s.trim())
            .filter(Boolean),
          units: textToUnits(units),
          notes: notes.trim(),
        });
      }}
    >
      <label>
        Name
        <input value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <label>
        Difficulty
        <select value={difficulty} onChange={(e) => setDifficulty(e.target.value as Comp["difficulty"])}>
          <option>Easy</option>
          <option>Medium</option>
          <option>Hard</option>
        </select>
      </label>
      <label>
        Game plan
        <input value={plan} onChange={(e) => setPlan(e.target.value)} placeholder="Fast 8, reroll at 6…" />
      </label>
      <label>
        Traits (comma separated)
        <input value={traits} onChange={(e) => setTraits(e.target.value)} />
      </label>
      <label>
        Units, one per line as <code>Unit: item, item</code>
        <textarea rows={8} value={units} onChange={(e) => setUnits(e.target.value)} />
      </label>
      <label>
        Notes
        <textarea rows={3} value={notes} onChange={(e) => setNotes(e.target.value)} />
      </label>
      <div className="row">
        <button type="submit" className="primary">
          Save
        </button>
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}
