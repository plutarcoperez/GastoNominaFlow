import { useEffect, useRef, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { Download, Loader2, RefreshCw, X } from "lucide-react";

import { Button } from "@/components/ui/button";
import { isTauri } from "@/lib/tauri";

type UpdateState = "idle" | "downloading" | "installing" | "error";

/**
 * Verifica actualizaciones al iniciar la app instalada.
 *
 * En desarrollo no consulta el servidor para no interferir con el flujo local.
 */
export function UpdateBanner() {
  const updateRef = useRef<Update | null>(null);
  const [update, setUpdate] = useState<Update | null>(null);
  const [dismissed, setDismissed] = useState(false);
  const [state, setState] = useState<UpdateState>("idle");
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState({ downloaded: 0, total: 0 });

  useEffect(() => {
    if (!isTauri || import.meta.env.DEV) return;

    let cancelled = false;
    const timer = window.setTimeout(() => {
      void (async () => {
        try {
          const found = await check({ timeout: 15000 });
          if (cancelled) {
            if (found) await found.close();
            return;
          }
          if (found) {
            updateRef.current = found;
            setUpdate(found);
          }
        } catch (err) {
          // Si el servidor de actualizaciones no está disponible, la app
          // sigue funcionando normalmente.
          console.warn("No se pudo verificar actualizaciones:", err);
        }
      })();
    }, 2500);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
      const current = updateRef.current;
      updateRef.current = null;
      if (current) void current.close();
    };
  }, []);

  const handleLater = () => {
    setDismissed(true);
    const current = updateRef.current;
    updateRef.current = null;
    setUpdate(null);
    if (current) void current.close();
  };

  const handleInstall = async () => {
    if (!update || state === "downloading" || state === "installing") return;

    setState("downloading");
    setError(null);
    setProgress({ downloaded: 0, total: 0 });

    try {
      await update.downloadAndInstall(
        (event) => {
          if (event.event === "Started") {
            setProgress({
              downloaded: 0,
              total: event.data.contentLength ?? 0,
            });
          } else if (event.event === "Progress") {
            setProgress((prev) => ({
              ...prev,
              downloaded: prev.downloaded + event.data.chunkLength,
            }));
          } else if (event.event === "Finished") {
            setState("installing");
          }
        },
        { restartAfterInstall: true },
      );

      await relaunch();
    } catch (err) {
      setState("error");
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  if (!update || dismissed) return null;

  const percent =
    progress.total > 0
      ? Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
      : 0;

  return (
    <div
      className="animate-slide-in fixed bottom-6 right-6 z-[70] w-full max-w-md rounded-xl border border-primary/30 bg-surface p-4 shadow-2xl"
      role="status"
      aria-live="polite"
    >
      <div className="flex items-start gap-3">
        <div className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
          <Download className="size-5" />
        </div>
        <div className="min-w-0 flex-1">
          <p className="text-sm font-semibold">Nueva versión disponible</p>
          <p className="mt-0.5 text-xs text-muted-foreground">
            v{update.version} · versión actual v{update.currentVersion}
          </p>
          {update.body && (
            <p className="mt-2 line-clamp-3 whitespace-pre-line text-xs text-muted-foreground">
              {update.body}
            </p>
          )}

          {state === "downloading" && (
            <div className="mt-3">
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted">
                <div
                  className="h-full rounded-full bg-primary transition-all duration-300"
                  style={{ width: `${Math.max(percent, 3)}%` }}
                />
              </div>
              <p className="mt-1 text-xs text-muted-foreground">
                Descargando… {percent}%
              </p>
            </div>
          )}

          {state === "installing" && (
            <p className="mt-2 flex items-center gap-1.5 text-xs text-muted-foreground">
              <Loader2 className="size-3 animate-spin" />
              Instalando y reiniciando…
            </p>
          )}

          {state === "error" && error && (
            <p className="mt-2 whitespace-pre-line text-xs text-destructive">
              {error}
            </p>
          )}
        </div>
        <button
          type="button"
          onClick={handleLater}
          className="rounded-md p-0.5 text-muted-foreground transition-colors hover:bg-accent"
          title="Cerrar"
          aria-label="Cerrar aviso de actualización"
        >
          <X className="size-4" />
        </button>
      </div>

      <div className="mt-3 flex justify-end gap-2">
        <Button
          variant="ghost"
          size="sm"
          onClick={handleLater}
          disabled={state === "downloading" || state === "installing"}
        >
          Más tarde
        </Button>
        <Button
          size="sm"
          onClick={() => void handleInstall()}
          disabled={state === "downloading" || state === "installing"}
        >
          {state === "downloading" || state === "installing" ? (
            <Loader2 className="size-4 animate-spin" />
          ) : state === "error" ? (
            <RefreshCw className="size-4" />
          ) : (
            <Download className="size-4" />
          )}
          {state === "downloading"
            ? "Descargando…"
            : state === "installing"
              ? "Instalando…"
              : state === "error"
                ? "Reintentar"
                : "Actualizar ahora"}
        </Button>
      </div>
    </div>
  );
}
