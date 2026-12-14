import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { check } from "@tauri-apps/plugin-updater";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Briefcase,
  Check,
  CheckCircle2,
  Code2,
  Copy,
  Download,
  LifeBuoy,
  Loader2,
  Mail,
  Phone,
  RefreshCw,
  Server,
  Users,
  X,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  getAppConfig,
  getDbConfig,
  getDbConnectionInfo,
  isTauri,
} from "@/lib/tauri";
import type { DbConnectionInfo } from "@/types";

interface AboutDialogProps {
  open: boolean;
  onClose: () => void;
}

const TEAM = [
  {
    area: "Consultoría y Gestión del Proyecto",
    name: "Isabel Hernández",
    description: "Estrategia, alcance y relación con el cliente",
    email: "izahernandez2712@gmail.com",
    phone: "+52 477 266 3632",
    phoneHref: "tel:+524772663632",
    Icon: Briefcase,
  },
  {
    area: "Desarrollo y Soporte Técnico",
    name: "Plutarco Pérez Flores",
    description: "Arquitectura de software, programación y mantenimiento",
    email: "plutarco.perez.flores@hotmail.com",
    phone: "+52 22 123 7155",
    phoneHref: "tel:+52221237155",
    Icon: Code2,
  },
] as const;

const REPORT_TO =
  "izahernandez2712@gmail.com,plutarco.perez.flores@hotmail.com";

function systemInfo(): string {
  const ua = navigator.userAgent;
  const full = ua.match(/Windows NT [\d.]+; (?:Win64; )?(?:x64|ARM64)/i);
  if (full) return full[0];
  const nt = ua.match(/Windows NT [\d.]+/i);
  return nt ? nt[0] : navigator.platform || "Windows";
}

/**
 * Información de la aplicación. ATK es el propietario del desarrollo.
 */
export function AboutDialog({ open, onClose }: AboutDialogProps) {
  const [version, setVersion] = useState("0.1.1");
  const [checking, setChecking] = useState(false);
  const [available, setAvailable] = useState<string | null>(null);
  const [upToDate, setUpToDate] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [bases, setBases] = useState<string[]>([]);
  const [folder, setFolder] = useState<string | null>(null);
  const [connection, setConnection] = useState<DbConnectionInfo | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!open || !isTauri) return;
    getVersion()
      .then((value) => setVersion(value))
      .catch(() => {
        /* en modo web no hay versión de Tauri */
      });
    getDbConfig()
      .then((cfg) => {
        const names = Array.from(
          new Set(cfg.entries.map((entry) => entry.name.trim())),
        )
          .filter(Boolean)
          .sort();
        setBases(names);
      })
      .catch(() => {
        /* sin configuración de bases */
      });
    getAppConfig()
      .then((cfg) => setFolder(cfg.defaultFolder))
      .catch(() => {
        /* sin carpeta configurada */
      });
    getDbConnectionInfo()
      .then(setConnection)
      .catch(() => {
        /* sin datos de conexión */
      });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    setAvailable(null);
    setUpToDate(false);
    setError(null);
    setCopied(false);
    const handler = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [open, onClose]);

  if (!open) return null;

  const handleCheck = async () => {
    if (!isTauri || checking) return;
    setChecking(true);
    setAvailable(null);
    setUpToDate(false);
    setError(null);

    try {
      const found = await check({ timeout: 15000 });
      if (found) {
        setAvailable(found.version);
        await found.close();
      } else {
        setUpToDate(true);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setChecking(false);
    }
  };

  const buildSummary = () =>
    [
      `Versión: ${version}`,
      `Sistema: ${systemInfo()}`,
      `Carpeta: ${folder?.trim() || "no configurada"}`,
      `Bases configuradas: ${bases.length ? bases.join(", ") : "ninguna"}`,
      `Fecha: ${new Date().toLocaleString("es-MX")}`,
    ].join("\n");

  const handleReport = () => {
    const body = [
      "Describe el problema (qué hiciste, qué esperabas y qué pasó):",
      "",
      "",
      "--- Datos técnicos (no borrar) ---",
      buildSummary(),
    ].join("\n");
    const subject = `[GastoNominaFlow] Reporte de problema - v${version}`;
    const url = `mailto:${REPORT_TO}?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`;
    void openUrl(url);
  };

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(buildSummary());
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2500);
    } catch {
      setCopied(false);
    }
  };

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center p-4">
      <div
        className="animate-fade-in absolute inset-0 bg-black/50 backdrop-blur-sm"
        onClick={onClose}
      />
      <div className="animate-slide-in relative max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-xl border border-border bg-surface shadow-2xl">
        <div className="flex justify-end p-3">
          <button
            type="button"
            onClick={onClose}
            className="rounded-md p-1 text-muted-foreground transition-colors hover:bg-accent"
            aria-label="Cerrar"
          >
            <X className="size-5" />
          </button>
        </div>

        <div className="flex flex-col items-center px-6 pb-6">
          <div className="flex h-24 w-full max-w-[260px] items-center justify-center rounded-xl bg-slate-950 p-5 ring-1 ring-white/10">
            <img
              src="/atk-logo@2x.png"
              alt="ATK"
              className="max-h-14 w-auto"
            />
          </div>
          <p className="mt-4 text-lg font-semibold">GastoNominaFlow</p>
          <p className="text-xs text-muted-foreground">Versión {version}</p>
          <Badge variant="info" className="mt-2">
            ATENTIK Administración
          </Badge>
        </div>

        <div className="space-y-3 border-t border-border p-5 text-sm">
          <Row label="Propietario" value="ATENTIK Administración (ATK)" />
          <Row label="RFC" value="AAD131128U36" />
          <Row
            label="Producto"
            value="Gasto Nómina · CFDI Nómina 1.2 · Intelisis"
          />
          <Row
            label="Actualizaciones"
            value="Automáticas desde el repositorio de releases"
          />

          <div className="rounded-lg border border-border bg-background/40 p-3">
            <p className="flex items-center gap-1.5 text-xs font-semibold">
              <Server className="size-3.5 text-primary" />
              Conexión a Intelisis
            </p>
            <div className="mt-2 space-y-1 text-xs">
              <Row
                label="Servidor SQL"
                value={
                  connection?.configured
                    ? `${connection.server}:${connection.port}`
                    : "Sin configurar"
                }
              />
              <Row label="Usuario SQL" value={connection?.user || "—"} />
              <Row
                label="Contraseña"
                value={
                  connection
                    ? connection.passwordEncrypted
                      ? "Cifrada (Fernet)"
                      : connection.hasPassword
                        ? "Texto plano"
                        : "No configurada"
                    : "—"
                }
              />
            </div>
            {connection?.passwordError && (
              <p className="mt-1 text-[11px] text-destructive">
                {connection.passwordError}
              </p>
            )}
            <p className="mt-2 break-all text-[11px] text-muted-foreground">
              .env: {connection?.envSource ?? "no encontrado"}
            </p>
            <p className="break-all text-[11px] text-muted-foreground">
              db_config.json: {connection?.dbConfigSource ?? "no encontrado"}
            </p>
            {connection && !connection.configured && (
              <p className="mt-1 text-[11px] text-destructive">
                Sin conexión SQL configurada.
              </p>
            )}
          </div>

          <div className="pt-1">
            <Button
              variant="outline"
              size="sm"
              onClick={() => void handleCheck()}
              disabled={checking}
            >
              {checking ? (
                <Loader2 className="size-4 animate-spin" />
              ) : (
                <RefreshCw className="size-4" />
              )}
              {checking ? "Buscando…" : "Buscar actualizaciones"}
            </Button>

            {available && (
              <p className="mt-2 flex items-center gap-1.5 text-xs text-primary">
                <Download className="size-3.5" />
                Nueva versión disponible: v{available}. Cierra este aviso y usa
                el botón de actualizar.
              </p>
            )}
            {upToDate && (
              <p className="mt-2 flex items-center gap-1.5 text-xs text-muted-foreground">
                <CheckCircle2 className="size-3.5" />
                Estás en la última versión.
              </p>
            )}
            {error && (
              <p className="mt-2 text-xs text-destructive">{error}</p>
            )}
          </div>

          <div className="space-y-2 border-t border-border pt-3">
            <p className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
              <Users className="size-3.5" />
              Nuestro Equipo de Trabajo
            </p>
            {TEAM.map((member) => (
              <div
                key={member.email}
                className="rounded-lg border border-border bg-background/40 p-3"
              >
                <p className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                  <member.Icon className="size-3.5 text-primary" />
                  {member.area}
                </p>
                <p className="mt-1 font-medium">{member.name}</p>
                <p className="text-xs text-muted-foreground">
                  {member.description}
                </p>
                <div className="mt-2 flex flex-col gap-1 text-xs">
                  <a
                    href={`mailto:${member.email}`}
                    className="flex items-center gap-1.5 text-muted-foreground transition-colors hover:text-primary hover:underline"
                  >
                    <Mail className="size-3.5" />
                    {member.email}
                  </a>
                  <a
                    href={member.phoneHref}
                    className="flex items-center gap-1.5 text-muted-foreground transition-colors hover:text-primary hover:underline"
                  >
                    <Phone className="size-3.5" />
                    {member.phone}
                  </a>
                </div>
              </div>
            ))}
          </div>

          <div className="rounded-lg border border-border p-3">
            <p className="flex items-center gap-1.5 text-xs font-semibold">
              <LifeBuoy className="size-3.5 text-primary" />
              ¿Problemas con la aplicación?
            </p>
            <p className="mt-1 text-xs text-muted-foreground">
              Abre tu correo con el asunto y los datos técnicos ya incluidos
              (versión, Windows y bases configuradas).
            </p>
            <div className="mt-2 flex flex-wrap gap-2">
              <Button size="sm" onClick={handleReport}>
                <Mail className="size-4" />
                Reportar un problema
              </Button>
              <Button
                variant="outline"
                size="sm"
                onClick={() => void handleCopy()}
              >
                {copied ? (
                  <Check className="size-4" />
                ) : (
                  <Copy className="size-4" />
                )}
                {copied ? "Copiado" : "Copiar datos técnicos"}
              </Button>
            </div>
          </div>

          <p className="rounded-lg bg-primary/5 px-3 py-2 text-center text-[11px] font-medium text-muted-foreground ring-1 ring-primary/10">
            Sistema desarrollado a medida para ATENTIK ADMINISTRACIÓN
          </p>

          <p className="text-[11px] text-muted-foreground">
            © {new Date().getFullYear()} ATENTIK Administración. Todos los
            derechos reservados.
          </p>
        </div>
      </div>
    </div>
  );
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-start justify-between gap-3">
      <span className="text-muted-foreground">{label}</span>
      <span className="text-right font-medium">{value}</span>
    </div>
  );
}
