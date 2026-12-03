import { useEffect, useState, type ReactNode } from "react";
import { AlertTriangle, FileCode2, X } from "lucide-react";

import {
  OverallBadge,
  ProviderLookupBadge,
  SatBadge,
} from "@/components/StatusBadge";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  formatCurrency,
  formatDate,
  formatDateTime,
  formatNumber,
  lookupLabel,
  periodicidadLabel,
  tipoContratoLabel,
  tipoDeduccionLabel,
  tipoJornadaLabel,
  tipoNominaLabel,
  tipoOtroPagoLabel,
  tipoPercepcionLabel,
  tipoRegimenLabel,
} from "@/lib/format";
import { openFile } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import type { NominaCfdi, ProcessedNomina } from "@/types";

interface NominaDetailModalProps {
  item: ProcessedNomina | null;
  onClose: () => void;
  isSample?: boolean;
}

type TabId =
  | "general"
  | "empleado"
  | "percepciones"
  | "deducciones"
  | "otros"
  | "validaciones";

const tabs: { id: TabId; label: string }[] = [
  { id: "general", label: "General" },
  { id: "empleado", label: "Empleado" },
  { id: "percepciones", label: "Percepciones" },
  { id: "deducciones", label: "Deducciones" },
  { id: "otros", label: "Otros pagos" },
  { id: "validaciones", label: "Validaciones" },
];

export function NominaDetailModal({
  item,
  onClose,
  isSample,
}: NominaDetailModalProps) {
  const [tab, setTab] = useState<TabId>("general");

  useEffect(() => {
    setTab("general");
  }, [item?.nomina.uuid]);

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [onClose]);

  if (!item) return null;
  const { nomina } = item;

  return (
    <div className="fixed inset-0 z-50 flex justify-end">
      <div
        className="animate-fade-in absolute inset-0 bg-black/50 backdrop-blur-sm"
        onClick={onClose}
      />
      <div className="animate-slide-in-right relative flex h-full w-full max-w-4xl flex-col border-l border-border bg-surface shadow-2xl">
        {/* Encabezado */}
        <div className="flex items-start justify-between gap-4 border-b border-border p-5">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <OverallBadge status={item.overall} />
              <SatBadge status={item.sat.status} />
              {item.sat.isMock && <Badge variant="warning">SAT simulado</Badge>}
            </div>
            <h2 className="mt-2 truncate text-lg font-semibold">
              {nomina.receptor.nombre}
            </h2>
            <p className="truncate text-xs text-muted-foreground">
              {nomina.emisor.nombre} · {nomina.datos.tipoNomina === "E" ? "Extraordinaria" : "Ordinaria"}{" "}
              · {formatDate(nomina.datos.fechaPago)}
            </p>
            <p className="mt-0.5 font-mono text-xs text-muted-foreground">
              {nomina.uuid || "Sin UUID"}
            </p>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              onClick={() => void openFile(nomina.rutaXml)}
              title={nomina.rutaXml}
            >
              <FileCode2 className="size-4" />
              Abrir XML
            </Button>
            <Button variant="ghost" size="icon" onClick={onClose} title="Cerrar">
              <X className="size-5" />
            </Button>
          </div>
        </div>

        {/* Tabs */}
        <div className="flex gap-1 overflow-x-auto border-b border-border px-4">
          {tabs.map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id)}
              className={cn(
                "whitespace-nowrap border-b-2 px-3 py-3 text-sm font-medium transition-colors",
                tab === t.id
                  ? "border-primary text-foreground"
                  : "border-transparent text-muted-foreground hover:text-foreground",
              )}
            >
              {t.label}
            </button>
          ))}
        </div>

        {/* Contenido */}
        <div className="flex-1 overflow-y-auto p-5">
          {tab === "general" && (
            <GeneralTab item={item} isSample={isSample} />
          )}
          {tab === "empleado" && <EmpleadoTab nomina={nomina} />}
          {tab === "percepciones" && <PercepcionesTab nomina={nomina} />}
          {tab === "deducciones" && <DeduccionesTab nomina={nomina} />}
          {tab === "otros" && <OtrosPagosTab nomina={nomina} />}
          {tab === "validaciones" && <ValidacionesTab item={item} />}
        </div>
      </div>
    </div>
  );
}

function GeneralTab({
  item,
  isSample,
}: {
  item: ProcessedNomina;
  isSample?: boolean;
}) {
  const { nomina } = item;
  const { datos } = nomina;
  const periodo =
    datos.fechaInicialPago && datos.fechaFinalPago
      ? `${formatDate(datos.fechaInicialPago)} — ${formatDate(datos.fechaFinalPago)}`
      : "—";

  return (
    <div className="space-y-5">
      {item.warnings.length > 0 && (
        <div className="rounded-lg border border-warning/30 bg-warning/10 p-3 text-sm text-warning-foreground dark:text-warning">
          <p className="flex items-center gap-2 font-medium">
            <AlertTriangle className="size-4" />
            {item.warnings.length} aviso(s) detectado(s)
          </p>
          <ul className="mt-2 list-disc space-y-1 pl-6 text-xs">
            {item.warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </div>
      )}

      <ProviderLookupSection item={item} isSample={isSample} />

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <TotalCard
          label="Percepciones"
          value={formatCurrency(datos.totalPercepciones, nomina.moneda)}
          tone="success"
        />
        <TotalCard
          label="Deducciones"
          value={formatCurrency(datos.totalDeducciones, nomina.moneda)}
          tone="danger"
        />
        <TotalCard
          label="Otros pagos"
          value={formatCurrency(datos.totalOtrosPagos, nomina.moneda)}
          tone="neutral"
        />
        <TotalCard
          label="Neto"
          value={formatCurrency(nomina.total, nomina.moneda)}
          tone="primary"
        />
      </div>

      <div className="grid gap-x-6 gap-y-4 sm:grid-cols-2 lg:grid-cols-3">
        <DataRow label="Empresa" value={nomina.emisor.nombre} />
        <DataRow label="RFC emisor" value={nomina.emisor.rfc} mono />
        <DataRow label="Régimen fiscal emisor" value={nomina.emisor.regimenFiscal} />

        <DataRow label="Empleado" value={nomina.receptor.nombre} />
        <DataRow label="RFC receptor" value={nomina.receptor.rfc} mono />
        <DataRow label="CURP" value={datos.receptor.curp} mono />

        <DataRow
          label="Tipo de nómina"
          value={lookupLabel(tipoNominaLabel, datos.tipoNomina)}
        />
        <DataRow label="Fecha de pago" value={formatDate(datos.fechaPago)} />
        <DataRow label="Periodo" value={periodo} />
        <DataRow label="Días pagados" value={formatNumber(datos.numDiasPagados, 2)} />
        <DataRow label="Registro patronal" value={datos.registroPatronal} mono />
        <DataRow label="RFC patrón origen" value={datos.rfcPatronOrigen} mono />

        <DataRow label="Serie / Folio" value={`${nomina.serie ?? "—"} / ${nomina.folio ?? "—"}`} />
        <DataRow label="Fecha de emisión" value={formatDateTime(nomina.fechaEmision)} />
        <DataRow label="Fecha de timbrado" value={formatDateTime(nomina.fechaTimbrado)} />

        <DataRow label="Moneda" value={nomina.moneda} />
        <DataRow label="Subtotal" value={formatCurrency(nomina.subtotal, nomina.moneda)} />
        <DataRow label="Total" value={formatCurrency(nomina.total, nomina.moneda)} />

        <DataRow label="Método de pago" value={nomina.metodoPago} />
        <DataRow label="Forma de pago" value={nomina.formaPago} />
        <DataRow label="Lugar de expedición" value={nomina.lugarExpedicion} mono />

        <DataRow label="Gravado" value={formatCurrency(datos.totalGravado, nomina.moneda)} />
        <DataRow label="Exento" value={formatCurrency(datos.totalExento, nomina.moneda)} />
        <DataRow label="Versión" value={`CFDI ${nomina.version} · Nómina ${datos.version}`} />
      </div>

      <div className="grid gap-x-6 gap-y-4 border-t border-border pt-4 sm:grid-cols-2">
        <DataRow label="UUID / Folio fiscal" value={nomina.uuid} mono />
        <DataRow label="Archivo" value={nomina.nombreArchivo} mono />
      </div>
    </div>
  );
}

function ProviderLookupSection({
  item,
  isSample,
}: {
  item: ProcessedNomina;
  isSample?: boolean;
}) {
  const lookup = item.providerLookup;

  const mensaje = lookup
    ? lookup.mensaje ??
      (lookup.conceptosFaltantes.length > 0
        ? `Faltan ${lookup.conceptosFaltantes.length} concepto(s) en la tabla Concepto (Modulo='GAS').`
        : lookup.sinProyecto
          ? "El RFC existe en Prov, pero no tiene proyecto asignado."
          : lookup.estado === "por_agregar"
            ? "El RFC del receptor existe en dbo.Prov."
            : "Sin detalle adicional.")
    : isSample
      ? "Datos de ejemplo: no se consulta SQL."
      : "Consultando dbo.Prov…";

  return (
    <div className="rounded-lg border border-border p-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            Proveedor
          </p>
          <p className="mt-1 text-sm">{mensaje}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <ProviderLookupBadge lookup={lookup} sample={isSample} />
          {lookup?.procesado && <Badge variant="success">Procesado</Badge>}
          {lookup?.conceptosFaltantes &&
            lookup.conceptosFaltantes.length > 0 && (
              <Badge variant="danger">Falta concepto</Badge>
            )}
          {lookup?.sinProyecto &&
            lookup.proveedor &&
            lookup.estado !== "sin_configuracion" &&
            lookup.estado !== "error" && (
              <Badge variant="warning">Sin proyecto</Badge>
            )}
        </div>
      </div>

      {lookup && (
        <div className="mt-4 grid gap-x-6 gap-y-3 sm:grid-cols-2 lg:grid-cols-3">
          <DataRow label="Base de datos" value={lookup.databaseName} mono />
          <DataRow label="Proveedor" value={lookup.proveedor} mono />
          <DataRow label="RFC proveedor" value={lookup.rfcProveedor} mono />
          <DataRow label="Nombre proveedor" value={lookup.nombreProveedor} />
          <DataRow
            label="Proyecto"
            value={
              lookup.proyecto ??
              (lookup.sinProyecto ? "Sin proyecto asignado" : null)
            }
          />
          <DataRow
            label="Procesado en Intelisis"
            value={lookup.procesado ? "Sí" : "No"}
          />
        </div>
      )}

      {lookup && lookup.conceptosFaltantes.length > 0 && (
        <div className="mt-3 rounded-md border border-destructive/30 bg-destructive/10 p-3 text-xs text-destructive">
          <p className="font-medium">
            Faltan conceptos en Concepto (Modulo='GAS'):
          </p>
          <ul className="mt-1 list-inside list-disc">
            {lookup.conceptosFaltantes.map((concepto) => (
              <li key={concepto}>{concepto}</li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

function EmpleadoTab({ nomina }: { nomina: NominaCfdi }) {
  const receptor = nomina.datos.receptor;
  return (
    <div className="grid gap-x-6 gap-y-4 sm:grid-cols-2 lg:grid-cols-3">
      <DataRow label="Nombre" value={nomina.receptor.nombre} />
      <DataRow label="RFC" value={nomina.receptor.rfc} mono />
      <DataRow label="CURP" value={receptor.curp} mono />
      <DataRow label="Número de seguridad social" value={receptor.numSeguridadSocial} mono />
      <DataRow label="Número de empleado" value={receptor.numEmpleado} mono />
      <DataRow label="Departamento" value={receptor.departamento} />
      <DataRow label="Puesto" value={receptor.puesto} />
      <DataRow label="Fecha de inicio laboral" value={formatDate(receptor.fechaInicioRelLaboral)} />
      <DataRow label="Antigüedad" value={receptor.antiguedad} />
      <DataRow
        label="Tipo de contrato"
        value={lookupLabel(tipoContratoLabel, receptor.tipoContrato)}
      />
      <DataRow label="Sindicalizado" value={receptor.sindicalizado} />
      <DataRow label="Tipo de jornada" value={lookupLabel(tipoJornadaLabel, receptor.tipoJornada)} />
      <DataRow label="Tipo de régimen" value={lookupLabel(tipoRegimenLabel, receptor.tipoRegimen)} />
      <DataRow
        label="Periodicidad de pago"
        value={lookupLabel(periodicidadLabel, receptor.periodicidadPago)}
      />
      <DataRow label="Riesgo de puesto" value={receptor.riesgoPuesto} />
      <DataRow label="Banco" value={receptor.banco} />
      <DataRow label="Cuenta bancaria" value={receptor.cuentaBancaria} mono />
      <DataRow
        label="Salario base de cotización"
        value={
          receptor.salarioBaseCotApor == null
            ? "—"
            : formatCurrency(receptor.salarioBaseCotApor, nomina.moneda)
        }
      />
      <DataRow
        label="Salario diario integrado"
        value={
          receptor.salarioDiarioIntegrado == null
            ? "—"
            : formatCurrency(receptor.salarioDiarioIntegrado, nomina.moneda)
        }
      />
      <DataRow label="Clave de entidad federativa" value={receptor.claveEntFed} />
    </div>
  );
}

function PercepcionesTab({ nomina }: { nomina: NominaCfdi }) {
  const { datos } = nomina;
  if (datos.percepciones.length === 0) {
    return <EmptyTab message="La nómina no tiene percepciones registradas." />;
  }

  return (
    <div className="overflow-hidden rounded-lg border border-border">
      <table className="w-full border-collapse text-sm">
        <thead>
          <tr className="border-b border-border bg-surface-muted/60 text-left text-xs uppercase tracking-wide text-muted-foreground">
            <th className="px-3 py-2 font-semibold">Tipo</th>
            <th className="px-3 py-2 font-semibold">Clave</th>
            <th className="px-3 py-2 font-semibold">Concepto</th>
            <th className="px-3 py-2 text-right font-semibold">Gravado</th>
            <th className="px-3 py-2 text-right font-semibold">Exento</th>
            <th className="px-3 py-2 text-right font-semibold">Total</th>
          </tr>
        </thead>
        <tbody>
          {datos.percepciones.map((p, index) => (
            <tr key={`${p.clave}-${index}`} className="border-b border-border/70 last:border-0">
              <td className="px-3 py-2 text-xs text-muted-foreground">
                {lookupLabel(tipoPercepcionLabel, p.tipoPercepcion)}
              </td>
              <td className="px-3 py-2 font-mono text-xs">{p.clave}</td>
              <td className="px-3 py-2">{p.concepto}</td>
              <td className="px-3 py-2 text-right tabular-nums">
                {formatCurrency(p.importeGravado, nomina.moneda)}
              </td>
              <td className="px-3 py-2 text-right tabular-nums">
                {formatCurrency(p.importeExento, nomina.moneda)}
              </td>
              <td className="px-3 py-2 text-right font-medium tabular-nums">
                {formatCurrency(p.importeTotal, nomina.moneda)}
              </td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr className="bg-surface-muted/40 font-semibold">
            <td className="px-3 py-2" colSpan={3}>
              Totales
            </td>
            <td className="px-3 py-2 text-right tabular-nums">
              {formatCurrency(datos.totalGravado, nomina.moneda)}
            </td>
            <td className="px-3 py-2 text-right tabular-nums">
              {formatCurrency(datos.totalExento, nomina.moneda)}
            </td>
            <td className="px-3 py-2 text-right tabular-nums">
              {formatCurrency(datos.totalPercepciones, nomina.moneda)}
            </td>
          </tr>
        </tfoot>
      </table>
    </div>
  );
}

function DeduccionesTab({ nomina }: { nomina: NominaCfdi }) {
  const { datos } = nomina;
  if (datos.deducciones.length === 0) {
    return <EmptyTab message="La nómina no tiene deducciones registradas." />;
  }

  return (
    <div className="overflow-hidden rounded-lg border border-border">
      <table className="w-full border-collapse text-sm">
        <thead>
          <tr className="border-b border-border bg-surface-muted/60 text-left text-xs uppercase tracking-wide text-muted-foreground">
            <th className="px-3 py-2 font-semibold">Tipo</th>
            <th className="px-3 py-2 font-semibold">Clave</th>
            <th className="px-3 py-2 font-semibold">Concepto</th>
            <th className="px-3 py-2 text-right font-semibold">Importe</th>
          </tr>
        </thead>
        <tbody>
          {datos.deducciones.map((d, index) => (
            <tr key={`${d.clave}-${index}`} className="border-b border-border/70 last:border-0">
              <td className="px-3 py-2 text-xs text-muted-foreground">
                {lookupLabel(tipoDeduccionLabel, d.tipoDeduccion)}
              </td>
              <td className="px-3 py-2 font-mono text-xs">{d.clave}</td>
              <td className="px-3 py-2">{d.concepto}</td>
              <td className="px-3 py-2 text-right tabular-nums">
                {formatCurrency(d.importe, nomina.moneda)}
              </td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr className="bg-surface-muted/40 font-semibold">
            <td className="px-3 py-2" colSpan={3}>
              Total deducciones
            </td>
            <td className="px-3 py-2 text-right tabular-nums">
              {formatCurrency(datos.totalDeducciones, nomina.moneda)}
            </td>
          </tr>
        </tfoot>
      </table>
    </div>
  );
}

function OtrosPagosTab({ nomina }: { nomina: NominaCfdi }) {
  const { datos } = nomina;
  const hasOtros = datos.otrosPagos.length > 0;
  const hasIncapacidades = datos.incapacidades.length > 0;

  if (!hasOtros && !hasIncapacidades) {
    return <EmptyTab message="La nómina no tiene otros pagos ni incapacidades." />;
  }

  return (
    <div className="space-y-5">
      {hasOtros && (
        <div>
          <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            Otros pagos
          </h3>
          <div className="overflow-hidden rounded-lg border border-border">
            <table className="w-full border-collapse text-sm">
              <thead>
                <tr className="border-b border-border bg-surface-muted/60 text-left text-xs uppercase tracking-wide text-muted-foreground">
                  <th className="px-3 py-2 font-semibold">Tipo</th>
                  <th className="px-3 py-2 font-semibold">Clave</th>
                  <th className="px-3 py-2 font-semibold">Concepto</th>
                  <th className="px-3 py-2 text-right font-semibold">Importe</th>
                  <th className="px-3 py-2 text-right font-semibold">Subsidio</th>
                </tr>
              </thead>
              <tbody>
                {datos.otrosPagos.map((p, index) => (
                  <tr key={`${p.clave}-${index}`} className="border-b border-border/70 last:border-0">
                    <td className="px-3 py-2 text-xs text-muted-foreground">
                      {lookupLabel(tipoOtroPagoLabel, p.tipoOtroPago)}
                    </td>
                    <td className="px-3 py-2 font-mono text-xs">{p.clave}</td>
                    <td className="px-3 py-2">{p.concepto}</td>
                    <td className="px-3 py-2 text-right tabular-nums">
                      {formatCurrency(p.importe, nomina.moneda)}
                    </td>
                    <td className="px-3 py-2 text-right tabular-nums">
                      {p.subsidioCausado == null
                        ? "—"
                        : formatCurrency(p.subsidioCausado, nomina.moneda)}
                    </td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr className="bg-surface-muted/40 font-semibold">
                  <td className="px-3 py-2" colSpan={3}>
                    Total otros pagos
                  </td>
                  <td className="px-3 py-2 text-right tabular-nums">
                    {formatCurrency(datos.totalOtrosPagos, nomina.moneda)}
                  </td>
                  <td />
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      )}

      {hasIncapacidades && (
        <div>
          <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            Incapacidades
          </h3>
          <div className="overflow-hidden rounded-lg border border-border">
            <table className="w-full border-collapse text-sm">
              <thead>
                <tr className="border-b border-border bg-surface-muted/60 text-left text-xs uppercase tracking-wide text-muted-foreground">
                  <th className="px-3 py-2 font-semibold">Días</th>
                  <th className="px-3 py-2 font-semibold">Tipo</th>
                  <th className="px-3 py-2 text-right font-semibold">Importe monetario</th>
                </tr>
              </thead>
              <tbody>
                {datos.incapacidades.map((inc, index) => (
                  <tr key={index} className="border-b border-border/70 last:border-0">
                    <td className="px-3 py-2 tabular-nums">{inc.diasIncapacidad}</td>
                    <td className="px-3 py-2">{inc.tipoIncapacidad}</td>
                    <td className="px-3 py-2 text-right tabular-nums">
                      {inc.importeMonetario == null
                        ? "—"
                        : formatCurrency(inc.importeMonetario, nomina.moneda)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}

function ValidacionesTab({ item }: { item: ProcessedNomina }) {
  const { sat } = item;
  return (
    <div className="space-y-5">
      <div className="rounded-lg border border-border p-4">
        <div className="flex items-center gap-2">
          <SatBadge status={sat.status} />
          {sat.isMock && <Badge variant="warning">Simulado</Badge>}
        </div>
        <p className="mt-2 text-sm">{sat.message ?? "Sin mensaje del SAT."}</p>
        <div className="mt-4 grid gap-x-6 gap-y-3 sm:grid-cols-2">
          <DataRow label="Consultado" value={formatDateTime(sat.checkedAt)} />
          <DataRow label="Cancelable" value={sat.esCancelable ?? "—"} />
          <DataRow label="Modo" value={sat.isMock ? "Simulación (mock)" : "Consulta real al SAT"} />
          <DataRow label="Estado general" value={item.overall} />
        </div>
      </div>

      <div>
        <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
          Avisos de estructura
        </h3>
        {item.warnings.length === 0 ? (
          <p className="rounded-lg border border-border bg-surface-muted/40 p-3 text-sm text-muted-foreground">
            Sin avisos: el complemento de nómina contiene los datos esperados.
          </p>
        ) : (
          <ul className="space-y-2">
            {item.warnings.map((warning) => (
              <li
                key={warning}
                className="flex items-start gap-2 rounded-lg border border-warning/30 bg-warning/10 p-3 text-sm text-warning-foreground dark:text-warning"
              >
                <AlertTriangle className="mt-0.5 size-4 shrink-0" />
                <span>{warning}</span>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}

function TotalCard({
  label,
  value,
  tone,
}: {
  label: string;
  value: string;
  tone: "success" | "danger" | "neutral" | "primary";
}) {
  const toneClass: Record<typeof tone, string> = {
    success: "border-success/30 bg-success/10 text-success",
    danger: "border-destructive/30 bg-destructive/10 text-destructive",
    neutral: "border-border bg-surface-muted/40 text-foreground",
    primary: "border-primary/30 bg-primary/10 text-primary",
  };
  return (
    <div className={cn("rounded-lg border p-3", toneClass[tone])}>
      <p className="text-xs opacity-80">{label}</p>
      <p className="mt-1 text-lg font-semibold tabular-nums">{value}</p>
    </div>
  );
}

function DataRow({
  label,
  value,
  mono,
}: {
  label: string;
  value: ReactNode;
  mono?: boolean;
}) {
  return (
    <div className="min-w-0">
      <p className="text-xs text-muted-foreground">{label}</p>
      <p
        className={cn(
          "mt-0.5 break-words text-sm",
          mono && "font-mono text-xs",
        )}
      >
        {value === null || value === undefined || value === "" ? "—" : value}
      </p>
    </div>
  );
}

function EmptyTab({ message }: { message: string }) {
  return (
    <p className="rounded-lg border border-border bg-surface-muted/40 p-4 text-sm text-muted-foreground">
      {message}
    </p>
  );
}
