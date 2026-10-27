// Keeps a tab's rendering failure inside that tab: the tab says what failed and the rest of the
// window keeps working. Keyed by tab and repository, so moving away and back tries again.
import { Component, type ReactNode } from "react";

export class TabGuard extends Component<{ children: ReactNode }, { error: string | null }> {
  state = { error: null as string | null };

  static getDerivedStateFromError(e: unknown) {
    return { error: e instanceof Error ? e.message : String(e) };
  }

  render() {
    if (this.state.error) {
      return <div className="t-body-sm err pad">Esta pestaña no se pudo mostrar: {this.state.error}</div>;
    }
    return this.props.children;
  }
}
