import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type UpdateInfo = { version: string; notes: string | null };

// Checks GitHub Releases once at startup. Dev builds always get null back.
export default function UpdateBanner() {
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<UpdateInfo | null>("check_for_update")
      .then(setUpdate)
      .catch(() => {}); // Offline or GitHub unreachable: try again next launch.
  }, []);

  if (!update) return null;

  function install() {
    setInstalling(true);
    setError(null);
    invoke("install_update").catch((e) => {
      setInstalling(false);
      setError(String(e));
    });
  }

  return (
    <div className="update-banner">
      <span>
        <strong>Overylay {update.version} is ready.</strong> {update.notes}
      </span>
      {error && <span className="update-error">Update failed: {error}</span>}
      <button className="primary" disabled={installing} onClick={install}>
        {installing ? "Updating…" : "Update and restart"}
      </button>
      <button disabled={installing} onClick={() => setUpdate(null)}>
        Later
      </button>
    </div>
  );
}
