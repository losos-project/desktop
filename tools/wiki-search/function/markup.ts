// What the function's JSX turns into: HTML as text, in place of React, whose
// server renderer is a hundred times the size of this whole function. `build`
// puts it where the compiled JSX asks for `react/jsx-runtime`.

type Props = Record<string, unknown>;
type Component = (props: Props) => unknown;

/** HTML that is written already, so it is not escaped again. */
class Html {
  constructor(private readonly text: string) {}

  toString(): string {
    return this.text;
  }
}

class Markup {
  /** Calls a component, or writes an element with what is in it. */
  static element(type: string | Component, { children, ...props }: Props): unknown {
    if (typeof type !== "string") return type({ children, ...props });
    const attributes = Object.entries(props).map(([name, value]) => Markup.attribute(name, value));
    const start = `<${type}${attributes.join("")}>`;
    return new Html(/^(meta|link|br)$/.test(type) ? start : `${start}${Markup.inside(children)}</${type}>`);
  }

  private static attribute(name: string, value: unknown): string {
    if (value === undefined || value === null || value === false || typeof value === "function") return "";
    const written = name === "className" ? "class" : name.toLowerCase();
    return value === true ? ` ${written}` : ` ${written}="${Markup.escape(String(value))}"`;
  }

  private static inside(child: unknown): string {
    if (Array.isArray(child)) return child.map((one) => Markup.inside(one)).join("");
    if (child instanceof Html) return String(child);
    return child === undefined || child === null || typeof child === "boolean" ? "" : Markup.escape(String(child));
  }

  private static escape(text: string): string {
    return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
  }
}

export const jsx = Markup.element;
export { jsx as jsxDEV, jsx as jsxs };
