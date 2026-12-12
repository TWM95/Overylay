import { useState } from "react";
import { plainName, starsOf } from "./tft";
import type { Comp, CompUnit } from "./types";

/** One unit per line: `Unit name ★★★: item, item, item`. Stars are the star goal. */
function unitsToText(comp: Comp): string {
  return comp.units
    .map((u) => {
      const stars = starsOf(u);
      const name = plainName(u.name) + (stars && stars >= 2 ? ` ${"★".repeat(stars)}` : "");
      return u.items.length ? `${name}: ${u.items.join(", ")}` : name;
    })
    .join("\n");
}

function textToUnits(text: string, old: CompUnit[]): CompUnit[] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const [rawName, items = ""] = line.split(":");
      const typed: CompUnit = {
        name: rawName.trim(),
        items: items
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean),
      };
      const name = plainName(typed.name);
      const stars = starsOf(typed);
      // Keep what the app knew about a unit (its id, item ids, carry) if it's unchanged.
      const before = old.find((u) => plainName(u.name) === name);
      const sameItems = before && before.items.join("|") === typed.items.join("|");
      return {
        name,
        items: typed.items,
        stars,
        ...(before?.apiName ? { apiName: before.apiName } : {}),
        ...(sameItems && before?.itemIds ? { itemIds: before.itemIds } : {}),
        ...(before?.carry ? { carry: true } : {}),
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
          units: textToUnits(units, comp.units),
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
        Units, one per line as <code>Unit: item, item</code>. Add <code>★★</code> or <code>★★★</code> (or{" "}
        <code>3*</code>) after a name for its star goal.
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
