import { useEffect, useMemo, useState } from "react";
import { AlertCircle, Check, Plus, RotateCcw, Save, Trash2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { isValidRfc, normalizeRfc } from "@/lib/projects";
import { isTauri, getDbConnectionInfo } from "@/lib/tauri";
import { formatearMensajeError } from "@/lib/utils";
import { useDbConfigStore } from "@/stores/dbConfigStore";
import type { DbConnectionInfo, DbMapping } from "@/types";

/** Normaliza el nombre de una base para comparar duplicados. */
function normalizeName(name: string): string {
  return name.trim().toUpperCase();
}

/** Valida el borrador completo antes de guardar. */
function validateDraft(rows: DbMapping[]): { ok: boolean; message: string | null } {
  const seen = new Set<string>();
  for (let i = 0; i < rows.length; i += 1) {
    const name = rows[i].name.trim();
    const rfc = normalizeRfc(rows[i].rfc_receptor);
    if (!name) {
      return { ok: false, message: `La fila ${i + 1} no tiene nombre de base de datos.` };
    }
    if (!rfc) {
      return { ok: false, message: `La fila ${i + 1} (${name}) no tiene RFC emisor.` };
    }
    if (!isValidRfc(rfc)) {
      return {
        ok: false,
        message: `El RFC de ${name} no es válido (12 o 13 caracteres, sin símbolos).`,
      };
    }
    if (seen.has(rfc)) {
      return { ok: false, message: `El RFC ${rfc} está repetido.` };
    }
    seen.add(rfc);
  }
  return { ok: true, message: null };
}

/**
 * Configuración de bases de datos: mapea cada **RFC emisor** (la empresa que
 * emite la nómina) con el **nombre de la base de datos Intelisis** asociada.
 *
 * El mapeo se guarda en `db_config.json` y se usará en la siguiente etapa para
 * seleccionar la base donde se genera el movimiento de Gasto Nómina.
 */
export function DatabaseSettings() {
  const config = useDbConfigStore((s) => s.config);
  const saveConfig = useDbConfigStore((s) => s.save);
  const reloadConfig = useDbConfigStore((s) => s.reload);
  const saving = useDbConfigStore((s) => s.saving);
  const error = useDbConfigStore((s) => s.error);

  const [draft, setDraft] = useState<DbMapping[]>([]);
  const [name, setName] = useState("");
  const [rfc, setRfc] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [justSaved, setJustSaved] = useState(false);
  const [connection, setConnection] = useState<DbConnectionInfo | null>(null);

  useEffect(() => {
    if (!isTauri) return;
    getDbConnectionInfo()
      .then(setConnection)
      .catch(() => {
        /* sin datos de conexión */
      });
  }, []);

  useEffect(() => {
    if (!config) return;
    setDraft(config.entries.map((entry) => ({ ...entry })));
  }, [config]);

  const dirty = useMemo(
    () => JSON.stringify(draft) !== JSON.stringify(config?.entries ?? []),
    [draft, config],
  );

  const validation = useMemo(() => validateDraft(draft), [draft]);

  const updateEntry = (index: number, patch: Partial<DbMapping>) => {
    setDraft((prev) =>
      prev.map((entry, i) => (i === index ? { ...entry, ...patch } : entry)),
    );
    setJustSaved(false);
  };

  const removeEntry = (index: number) => {
    setDraft((prev) => prev.filter((_, i) => i !== index));
    setJustSaved(false);
  };

  const handleAdd = () => {
    const trimmedName = normalizeName(name);
    const trimmedRfc = normalizeRfc(rfc);
    if (!trimmedName) {
      setFormError("Escribe el nombre de la base de datos.");
      return;
    }
    if (!trimmedRfc) {
      setFormError("Escribe el RFC emisor.");
      return;
    }
    if (!isValidRfc(trimmedRfc)) {
      setFormError("El RFC no es válido (12 o 13 caracteres, sin símbolos).");
      return;
    }
    if (draft.some((entry) => normalizeRfc(entry.rfc_receptor) === trimmedRfc)) {
      setFormError(`El RFC ${trimmedRfc} ya está registrado.`);
      return;
    }
    setDraft((prev) => [...prev, { name: trimmedName, rfc_receptor: trimmedRfc }]);
    setName("");
    setRfc("");
    setFormError(null);
    setJustSaved(false);
  };

  const handleSave = async () => {
    if (!validation.ok) return;
    try {
      await saveConfig(draft);
      setJustSaved(true);
    } catch {
      /* el error se muestra desde el store */
    }
  };

  const handleReset = () => {
    void reloadConfig();
    setFormError(null);
    setJustSaved(false);
  };

  return (
    <section>
      <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
        Bases de Datos
      </h3>
      <p className="mb-3 text-xs text-muted-foreground">
        Mapea el RFC emisor (la empresa que emite la nómina) con el nombre de la
        base de datos Intelisis. La contraseña del servidor se configura en el
        archivo <span className="font-mono">.env</span>. El mapeo se guarda en{" "}
        <span className="font-mono">db_config.json</span>.
      </p>

      {connection && (
        <div className="mb-3 rounded-lg border border-border bg-background/40 p-3 text-xs">
          <p>
            <span className="text-muted-foreground">Servidor SQL: </span>
            <span className="font-medium">
              {connection.configured
                ? `${connection.server}:${connection.port}`
                : "Sin configurar"}
            </span>
          </p>
          <p className="mt-1 break-all text-[11px] text-muted-foreground">
            .env: {connection.envSource ?? "no encontrado"}
          </p>
          <p className="break-all text-[11px] text-muted-foreground">
            db_config.json: {connection.dbConfigSource ?? "no encontrado"}
          </p>
          <p className="mt-1 text-[11px] text-muted-foreground">
            Contraseña:{" "}
            {connection.passwordEncrypted
              ? "cifrada (Fernet)"
              : connection.hasPassword
                ? "texto plano"
                : "no configurada"}
          </p>
          {connection.passwordError && (
            <p className="mt-1 text-[11px] text-destructive">
              {connection.passwordError}
            </p>
          )}
          {!connection.configured && (
            <p className="mt-1 text-[11px] text-destructive">
              Sin conexión SQL configurada.
            </p>
          )}
        </div>
      )}

      {!isTauri && (
        <p className="mb-3 rounded-md border border-warning/30 bg-warning/10 p-2 text-xs text-warning-foreground dark:text-warning">
          La configuración de bases de datos solo está disponible en la aplicación
          de escritorio.
        </p>
      )}

      {/* Formulario para agregar una base de datos */}
      <div className="mb-4 rounded-lg border border-border p-4">
        <p className="mb-2 text-xs font-medium">Agregar base de datos</p>
        <div className="flex flex-col gap-2 sm:flex-row">
          <Input
            value={name}
            placeholder="Nombre de la BD (p. ej. INTELISIS)"
            disabled={!isTauri}
            onChange={(e) => {
              setName(e.target.value.toUpperCase());
              setFormError(null);
            }}
            onKeyDown={(e) => e.key === "Enter" && handleAdd()}
          />
          <Input
            value={rfc}
            placeholder="RFC emisor (p. ej. AAD131128U36)"
            disabled={!isTauri}
            onChange={(e) => {
              setRfc(e.target.value.toUpperCase());
              setFormError(null);
            }}
            onKeyDown={(e) => e.key === "Enter" && handleAdd()}
          />
          <Button className="shrink-0" onClick={handleAdd} disabled={!isTauri}>
            <Plus className="size-4" />
            Agregar
          </Button>
        </div>
        {formError && (
          <p className="mt-2 whitespace-pre-line text-xs text-destructive">
            {formatearMensajeError(formError)}
          </p>
        )}
      </div>

      {/* Tabla de bases de datos configuradas */}
      {draft.length === 0 ? (
        <p className="rounded-lg border border-dashed border-border p-4 text-xs text-muted-foreground">
          No hay bases de datos configuradas. Agrega la primera arriba.
        </p>
      ) : (
        <div className="overflow-hidden rounded-lg border border-border">
          <table className="w-full border-collapse text-sm">
            <thead>
              <tr className="border-b border-border text-left text-xs text-muted-foreground">
                <th className="px-3 py-2 font-medium">Nombre de la Base de Datos</th>
                <th className="px-3 py-2 font-medium">RFC Emisor</th>
                <th className="w-12 px-3 py-2" />
              </tr>
            </thead>
            <tbody>
              {draft.map((entry, index) => {
                const invalid = !entry.name.trim() || !entry.rfc_receptor.trim();
                return (
                  <tr key={index} className="border-b border-border last:border-0">
                    <td className="px-3 py-2">
                      <Input
                        value={entry.name}
                        placeholder="INTELISIS"
                        aria-invalid={invalid}
                        disabled={!isTauri}
                        onChange={(e) => updateEntry(index, { name: normalizeName(e.target.value) })}
                      />
                    </td>
                    <td className="px-3 py-2">
                      <Input
                        value={entry.rfc_receptor}
                        placeholder="AAD131128U36"
                        aria-invalid={invalid}
                        disabled={!isTauri}
                        onChange={(e) =>
                          updateEntry(index, {
                            rfc_receptor: e.target.value.toUpperCase(),
                          })
                        }
                      />
                    </td>
                    <td className="px-3 py-2 text-right">
                      <Button
                        variant="ghost"
                        size="icon"
                        disabled={!isTauri}
                        onClick={() => removeEntry(index)}
                        title="Eliminar base de datos"
                      >
                        <Trash2 className="size-4" />
                      </Button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {/* Validación y guardado */}
      <div className="mt-4 space-y-3">
        {!validation.ok && (
          <p className="flex items-center gap-1.5 text-xs text-warning-foreground dark:text-warning">
            <AlertCircle className="size-3.5" />
            <span className="whitespace-pre-line">
              {formatearMensajeError(validation.message ?? "")}
            </span>
          </p>
        )}

        <div className="flex items-center gap-2">
          <Button
            onClick={() => void handleSave()}
            disabled={!dirty || saving || !validation.ok || !isTauri}
          >
            {justSaved && !dirty ? (
              <Check className="size-4" />
            ) : (
              <Save className="size-4" />
            )}
            {saving ? "Guardando…" : justSaved && !dirty ? "Guardado" : "Guardar"}
          </Button>
          <Button
            variant="ghost"
            onClick={handleReset}
            disabled={!dirty || saving || !isTauri}
          >
            <RotateCcw className="size-4" />
            Descartar cambios
          </Button>
        </div>

        {error && (
          <p className="whitespace-pre-line text-xs text-destructive">
            {formatearMensajeError(error)}
          </p>
        )}

        {config?.sourcePath && (
          <p className="text-xs text-muted-foreground">
            Archivo: <span className="font-mono">{config.sourcePath}</span>
          </p>
        )}
      </div>
    </section>
  );
}
