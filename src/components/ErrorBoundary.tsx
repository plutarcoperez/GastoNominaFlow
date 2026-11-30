import { Component, type ErrorInfo, type ReactNode } from "react";
import { AlertOctagon } from "lucide-react";

import { Button } from "@/components/ui/button";
import { formatearMensajeError } from "@/lib/utils";

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
}

/** Captura errores de renderizado y muestra una pantalla de recuperación. */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("ErrorBoundary:", error, info.componentStack);
  }

  render() {
    if (this.state.error) {
      return (
        <div className="flex h-full flex-col items-center justify-center gap-4 p-8 text-center">
          <div className="flex size-14 items-center justify-center rounded-2xl bg-destructive/10 text-destructive">
            <AlertOctagon className="size-7" />
          </div>
          <div>
            <h1 className="text-lg font-semibold">Algo salió mal</h1>
            <p className="mt-1 max-w-md text-sm text-muted-foreground">
              Ocurrió un error inesperado en la interfaz. Puedes intentar recargar la
              aplicación.
            </p>
          </div>
          <pre className="max-w-lg overflow-auto whitespace-pre-wrap rounded-lg border border-border bg-surface p-3 text-left text-xs text-muted-foreground">
            {formatearMensajeError(this.state.error.message)}
          </pre>
          <Button onClick={() => this.setState({ error: null })}>Reintentar</Button>
        </div>
      );
    }
    return this.props.children;
  }
}
