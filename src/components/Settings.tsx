import { useEffect } from "react";
import { FolderOpen, Moon, Sun, X } from "lucide-react";

import { DatabaseSettings } from "@/components/DatabaseSettings";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { isTauri, pickFolder } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { useDbConfigStore } from "@/stores/dbConfigStore";
import { useSettingsStore } from "@/stores/settingsStore";

interface SettingsProps {
  open: boolean;
  onClose: () => void;
}

export function Settings({ open, onClose }: SettingsProps) {
  const theme = useSettingsStore((s) => s.theme);
  const setTheme = useSettingsStore((s) => s.setTheme);
  const satMode = useSettingsStore((s) => s.satMode);
  const setSatMode = useSettingsStore((s) => s.setSatMode);
  const generacionMode = useSettingsStore((s) => s.generacionMode);
  const setGeneracionMode = useSettingsStore((s) => s.setGeneracionMode);
  const defaultFolder = useSettingsStore((s) => s.defaultFolder);
  const setDefaultFolder = useSettingsStore((s) => s.setDefaultFolder);

  const loadDbConfig = useDbConfigStore((s) => s.load);

  useEffect(() => {
    if (!open || !isTauri) return;
    void loadDbConfig();
  }, [open, loadDbConfig]);

  if (!open) return null;

  const handleSelectDefault = async () => {
    if (!isTauri) return;
    const folder = await pickFolder();
    if (folder) setDefaultFolder(folder);
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end">
      <div
        className="animate-fade-in absolute inset-0 bg-black/50 backdrop-blur-sm"
        onClick={onClose}
      />
      <div className="animate-slide-in-right relative flex h-full w-full max-w-xl flex-col border-l border-border bg-surface shadow-2xl">
        <div className="flex items-center justify-between border-b border-border p-5">
          <h2 className="text-lg font-semibold">Configuración</h2>
          <Button variant="ghost" size="icon" onClick={onClose} title="Cerrar">
            <X className="size-5" />
          </Button>
        </div>

        <div className="flex-1 space-y-8 overflow-y-auto p-5">
          {/* Apariencia */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Apariencia
            </h3>
            <div className="grid grid-cols-2 gap-3">
              <ThemeOption
                active={theme === "light"}
                onClick={() => setTheme("light")}
                icon={<Sun className="size-4" />}
                label="Claro"
              />
              <ThemeOption
                active={theme === "dark"}
                onClick={() => setTheme("dark")}
                icon={<Moon className="size-4" />}
                label="Oscuro"
              />
            </div>
          </section>

          {/* Validación SAT */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Validación SAT
            </h3>
            <div className="flex items-center justify-between rounded-lg border border-border p-4">
              <div className="pr-4">
                <p className="text-sm font-medium">Usar validación real del SAT</p>
                <p className="mt-0.5 text-xs text-muted-foreground">
                  El servicio del SAT puede ser lento o inestable. En modo simulación
                  (mock) las validaciones se generan localmente.
                </p>
              </div>
              <Switch
                checked={satMode === "real"}
                onCheckedChange={(checked) => setSatMode(checked ? "real" : "mock")}
                aria-label="Validación real del SAT"
              />
            </div>
          </section>

          {/* Generación de Gasto Nómina */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Generación de Gasto Nómina
            </h3>
            <div className="flex items-center justify-between rounded-lg border border-border p-4">
              <div className="pr-4">
                <p className="text-sm font-medium">Insertar en Intelisis</p>
                <p className="mt-0.5 text-xs text-muted-foreground">
                  Activado, la generación escribirá 1 movimiento de Gasto Nómina por
                  CFDI. Desactivado, solo se simula (no se escribe nada).
                </p>
              </div>
              <Switch
                checked={generacionMode === "real"}
                onCheckedChange={(checked) =>
                  setGeneracionMode(checked ? "real" : "mock")
                }
                aria-label="Inserción real en Intelisis"
              />
            </div>
            <p className="mt-2 rounded-md border border-border bg-surface-muted/40 p-2 text-xs text-muted-foreground">
              La pantalla de generación y la escritura en Intelisis se implementarán
              en la siguiente etapa. Esta preferencia ya queda guardada para esa fase.
            </p>
            {generacionMode === "real" && (
              <p className="mt-2 rounded-md border border-warning/30 bg-warning/10 p-2 text-xs text-warning-foreground dark:text-warning">
                Modo real seleccionado. Aún no se escribe en Intelisis porque la
                generación no está habilitada en esta versión.
              </p>
            )}
          </section>

          {/* Carpeta por defecto */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Carpeta por defecto
            </h3>
            <div className="flex items-center gap-2">
              <Input
                value={defaultFolder ?? ""}
                readOnly
                placeholder="Sin carpeta configurada"
              />
              <Button variant="outline" onClick={handleSelectDefault} disabled={!isTauri}>
                <FolderOpen className="size-4" />
                Elegir
              </Button>
            </div>
            {defaultFolder && (
              <button
                type="button"
                className="mt-2 text-xs text-muted-foreground underline-offset-2 hover:underline"
                onClick={() => setDefaultFolder(null)}
              >
                Quitar carpeta por defecto
              </button>
            )}
          </section>

          {/* Bases de datos */}
          <DatabaseSettings />
        </div>
      </div>
    </div>
  );
}

function ThemeOption({
  active,
  onClick,
  icon,
  label,
}: {
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  label: string;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "flex items-center justify-center gap-2 rounded-lg border p-3 text-sm font-medium transition-colors",
        active
          ? "border-primary bg-primary/10 text-primary"
          : "border-border hover:bg-accent",
      )}
    >
      {icon}
      {label}
    </button>
  );
}
