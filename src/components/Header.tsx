import { Info, Settings2 } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ThemeToggle } from "@/components/ThemeToggle";
import { useSettingsStore } from "@/stores/settingsStore";

interface HeaderProps {
  onOpenSettings: () => void;
  onOpenAbout: () => void;
}

export function Header({ onOpenSettings, onOpenAbout }: HeaderProps) {
  const satMode = useSettingsStore((s) => s.satMode);

  return (
    <header className="flex items-center justify-between border-b border-border bg-surface/80 px-6 py-3 backdrop-blur transition-colors duration-300">
      <div className="flex items-center gap-3">
        <div
          className="flex h-10 items-center justify-center rounded-xl bg-slate-950 px-2.5 ring-1 ring-white/10"
          title="ATENTIK Administración (ATK)"
        >
          <img src="/atk-logo.png" alt="ATK" className="h-4 w-auto" />
        </div>
        <div className="leading-tight">
          <h1 className="bg-gradient-to-r from-primary to-sky-400 bg-clip-text text-lg font-bold tracking-tight text-transparent">
            GastoNominaFlow
          </h1>
          <p className="text-xs text-muted-foreground">
            Gasto Nómina · CFDI Nómina 1.2 · Intelisis
          </p>
        </div>
      </div>

      <div className="flex items-center gap-2">
        {satMode === "mock" ? (
          <Badge variant="warning" title="Las validaciones SAT son simuladas">
            Modo simulación
          </Badge>
        ) : (
          <Badge variant="success" title="Consultando al SAT en tiempo real">
            Validación real SAT
          </Badge>
        )}
        <ThemeToggle />
        <Button
          variant="ghost"
          size="icon"
          onClick={onOpenAbout}
          title="Información"
          aria-label="Información"
        >
          <Info className="size-5" />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          onClick={onOpenSettings}
          title="Configuración"
          aria-label="Configuración"
        >
          <Settings2 className="size-5" />
        </Button>
      </div>
    </header>
  );
}
