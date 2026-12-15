// A React error boundary (SPEC-EDT-010 FR-27, FR-28): renders `fallback` instead of its
// children after they throw while rendering; `reset` renders them again.

import { Component, type ErrorInfo, type ReactNode } from "react";

export interface ErrorBoundaryProps {
  fallback: (error: unknown, reset: () => void) => ReactNode;
  children: ReactNode;
}

interface State {
  error: { value: unknown } | null;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, State> {
  override state: State = { error: null };

  static getDerivedStateFromError(error: unknown): State {
    return { error: { value: error } };
  }

  override componentDidCatch(error: unknown, info: ErrorInfo) {
    // The details are on screen; the console keeps the component stack for developers.
    console.error(error, info.componentStack);
  }

  reset = () => {
    this.setState({ error: null });
  };

  override render() {
    return this.state.error === null
      ? this.props.children
      : this.props.fallback(this.state.error.value, this.reset);
  }
}

/** The details of a thrown value as text: name, message and stack. */
export function errorDetails(error: unknown): string {
  if (error instanceof Error) {
    return error.stack?.includes(error.message) === true
      ? error.stack
      : `${error.name}: ${error.message}\n${error.stack ?? ""}`;
  }
  return String(error);
}
