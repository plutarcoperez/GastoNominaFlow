# GastoNominaFlow

Aplicación de escritorio para **leer, validar y revisar CFDI de nómina**
(Comprobante 4.0 + complemento **Nómina 1.2**) desde una carpeta de XML, como
paso previo a generar el movimiento de **Gasto Nómina** en el ERP **Intelisis**.

> **Estado (etapa 1):** pantalla de inicio, lectura recursiva de XML, dashboard,
> filtros, tabla de resultados, detalle por nómina, validación SAT (mock/real) y
> configuración sin EFOS. **La generación del movimiento en Intelisis se
> implementará en la siguiente etapa.**

---

## Características de esta etapa

- **Drag & drop de carpetas** desde el Explorador de Windows (o selección con el
  diálogo nativo).
- **Lectura recursiva** de todos los `.xml` de la carpeta y sus subcarpetas.
- **Parser de CFDI de nómina**: datos del comprobante, emisor, receptor, datos
  laborales del empleado, percepciones, deducciones, otros pagos e incapacidades.
- **Dashboard** con nóminas válidas, advertencias, inválidas, neto y
  percepciones.
- **Tabla ordenable y filtrable** por estado, SAT, tipo de nómina y texto
  (empleado, RFC, UUID, departamento, puesto, archivo).
- **Detalle por nómina** en pestañas: General, Empleado, Percepciones,
  Deducciones, Otros pagos y Validaciones.
- **Validación de vigencia SAT** con dos modos:
  - `mock`: respuestas simuladas para desarrollo.
  - `real`: cliente SOAP contra `ConsultaCFDIService`, con reintentos, backoff y
    caché persistente.
- **Avisos locales** de estructura: UUID/fecha de pago/CURP/número de empleado
  faltantes, días pagados en cero y diferencias entre el total del CFDI y
  percepciones − deducciones + otros pagos.
- **Configuración** con tema claro/oscuro, SAT, carpeta por defecto y mapeo
  **RFC receptor ↔ base de datos Intelisis**. **No incluye EFOS / Art. 69-B.**

---

## Stack

| Capa | Tecnología |
| --- | --- |
| Shell de escritorio | Tauri 2.x |
| Frontend | React 18 + TypeScript + Vite |
| Estilos | Tailwind CSS v3 |
| Estado | Zustand |
| Iconos | Lucide React |
| Backend | Rust (async, tokio) |
| Parsing XML | `roxmltree` |
| HTTP | `reqwest` (rustls) |

---

## Requisitos

- **Node.js** 18+ y **npm**
- **Rust** (edición 2021, rustc 1.77+)
- Windows 10/11 con **WebView2**
- Para compilar el instalador: **Tauri CLI** (viene como dependencia de npm)

---

## Ejecución

La forma más sencilla es usar el `.bat` incluido:

```bat
ejecutar.bat
```

El script es idempotente: verifica Node/Rust, instala dependencias si hace falta,
crea `.env` a partir de `.env.example` y lanza la app en modo desarrollo.

Otros modos:

```bat
ejecutar.bat build   :: compila el instalador (NSIS/MSI)
ejecutar.bat web     :: solo la interfaz web en http://localhost:1420
```

También se puede ejecutar manualmente:

```bash
npm install
copy .env.example .env
npm run tauri:dev
```

Para generar el instalador:

```bash
npm run tauri:build
```

Los artefactos quedan en `src-tauri/target/release/bundle/`.

---

## Uso

1. Abre la aplicación.
2. Arrastra una carpeta con XML de nómina o pulsa **Seleccionar carpeta**.
3. La app parsea todos los XML y muestra la tabla de inmediato; la validación
   SAT se resuelve en segundo plano (columna SAT con «Validando…»).
4. Revisa el dashboard, filtra y ordena.
5. Haz clic en una fila para abrir el detalle completo.
6. ¿No tienes XML a la mano? Pulsa **Ver datos de ejemplo**.

En `ejemplos/` hay tres XML de prueba (dos válidos y uno con avisos) para
probar la lectura de carpeta sin datos reales.

---

## Formato soportado

Se espera un **CFDI de nómina** con esta estructura:

```xml
<cfdi:Comprobante Version="4.0" TipoDeComprobante="N" ...>
  <cfdi:Emisor ... />
  <cfdi:Receptor ... />
  <cfdi:Conceptos>...</cfdi:Conceptos>
  <cfdi:Complemento>
    <nomina12:Nomina Version="1.2" TipoNomina="O" FechaPago="..." ...>
      <nomina12:Emisor RegistroPatronal="..." />
      <nomina12:Receptor Curp="..." NumEmpleado="..." ... />
      <nomina12:Percepciones>...</nomina12:Percepciones>
      <nomina12:Deducciones>...</nomina12:Deducciones>
      <nomina12:OtrosPagos>...</nomina12:OtrosPagos>
      <nomina12:Incapacidades>...</nomina12:Incapacidades>
    </nomina12:Nomina>
    <tfd:TimbreFiscalDigital UUID="..." FechaTimbrado="..." />
  </cfdi:Complemento>
</cfdi:Comprobante>
```

El parser busca los nodos por **nombre local**, así que funciona con distintos
prefijos de namespace (`nomina12:`, `nomina:`, etc.) y tolera CFDI 3.3/4.0.

Los conceptos del comprobante no se usan para el cálculo de la nómina: los
importes salen del complemento (`TotalPercepciones`, `TotalDeducciones`,
`TotalOtrosPagos`) y de cada percepción/deducción.

---

## Configuración

### `.env`

Todas las variables son opcionales. El `.bat` crea `.env` automáticamente.

| Variable | Descripción | Default |
| --- | --- | --- |
| `GASTONOMINAFLOW_DEFAULT_FOLDER` | Carpeta sugerida al iniciar | *(vacío)* |
| `SAT_VALIDATION_MODE` | `mock` o `real` | `mock` |
| `SAT_SERVICE_URL` | Endpoint SOAP de consulta SAT | `ConsultaCFDIService` |
| `SAT_API_TIMEOUT` | Timeout por consulta (ms) | `15000` |
| `SAT_API_MAX_RETRIES` | Reintentos con backoff | `3` |
| `SAT_MAX_CONCURRENCY` | Consultas SAT simultáneas | `8` |
| `SAT_CACHE_HOURS` | TTL del caché (vigente/no encontrado), horas | `24` |
| `SAT_CACHE_CANCELED_HOURS` | TTL del caché para cancelado, horas | `168` |
| `SAT_CACHE_ERROR_HOURS` | TTL del caché para error, horas | `1` |
| `GASTONOMINAFLOW_DB_CONFIG_FILE` | Ruta alterna del `db_config.json` | *(auto)* |

El modo SAT y el tema también se cambian desde la **pantalla de Configuración**
(se guardan en `localStorage`).

### Bases de datos Intelisis

En **Configuración → Bases de Datos** se asocia cada **RFC receptor** con el
**nombre de la base de datos**:

```json
{
  "AAD131128U36": "ADATENTIK",
  "ADE140108QI9": "INATELINK"
}
```

Se guarda en `%APPDATA%\GastoNominaFlow\db_config.json` (o en la ruta indicada
por `GASTONOMINAFLOW_DB_CONFIG_FILE`). En desarrollo también se acepta un
`db_config.json` en la raíz del proyecto. Hay una plantilla en
`db_config.example.json`.

---

## Estructura del proyecto

```
GastoNominaFlow/
├─ ejecutar.bat              # Lanzador idempotente
├─ ejemplos/                 # XML de nómina de prueba
├─ public/logo.svg
├─ src/                      # React + TypeScript
│  ├─ components/            # UI (tabla, detalle, configuración…)
│  ├─ hooks/                 # procesamiento, filtros, tema
│  ├─ lib/                   # tauri, formato, muestras, estado
│  ├─ stores/                # Zustand
│  └─ types/                 # tipos compartidos con Rust
└─ src-tauri/                # Backend Rust
   └─ src/
      ├─ commands/           # process_folder, parser, SAT, db_config
      ├─ models/             # Nómina 1.2, validaciones
      └─ utils/              # escaneo de carpetas, caché
```

---

## Pruebas

```bash
# Frontend (TypeScript + build)
npm run build

# Backend (parser, SAT, db_config, utilidades)
cd src-tauri
cargo test
```

Pruebas incluidas: parseo completo de Nómina 1.2, rechazo de CFDI sin
complemento, parseo de los ejemplos, caché SAT, respuestas SOAP, validación de
RFC y mapeo de bases de datos.

---

## Siguiente etapa: generación en Intelisis

Para implementar la escritura del movimiento de Gasto Nómina se necesitará:

1. Nombre del **stored procedure** o mecanismo de inserción en Intelisis.
2. **Parámetros** y orden esperado (cabecero y detalle).
3. **Tablas/campos** destino y reglas de negocio (empresa, proyecto, cuenta,
   centro de costos, concepto, moneda, tipo de cambio, etc.).
4. Un **ejemplo de movimiento ya generado** en Intelisis para validar el mapeo.

Con esos datos se agregará la pantalla de previsualización, el modo
simulación/real y la escritura transaccional.

---

## Publicación en GitHub

El proyecto ya está inicializado como repositorio git local. Para publicarlo:

1. Crea un repositorio vacío en GitHub (sin README ni `.gitignore`).
2. Agrega el remoto y sube:

```bash
git remote add origin https://github.com/<usuario>/GastoNominaFlow.git
git branch -M main
git push -u origin main
```

Si es la primera vez, Git Credential Manager abrirá el navegador para
autenticarte. También puedes instalar GitHub CLI:

```powershell
winget install --id GitHub.cli
gh auth login
gh repo create GastoNominaFlow --private --source . --push
```
