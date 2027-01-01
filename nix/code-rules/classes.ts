// Finds the open fields of a file's classes: fields and constructor
// parameters other code can read without a method. A class starts and ends
// at the start of a line and its members are two spaces in, as every file
// here is laid out.

export class ClassScanner {
  private bodies(text: string): string[] {
    return [...text.matchAll(/^(?:export )?(?:default )?(?:abstract )?class [^\n]*\n([\s\S]*?)^\}/gm)].map(
      (match) => match[1] ?? "",
    );
  }

  // `name: Type;`, `name = value;` or `name;` with no `private`, `#` or
  // `protected`. An arrow function is a method, and an `override` or React's
  // own `state` has to be open.
  private declared(body: string): string[] {
    const field = /^  ((?:(?:public|readonly|static|declare|accessor) )*)([A-Za-z_$][\w$]*)[?!]?\s*(?::|=|;)(.*)$/gm;
    return [...body.matchAll(field)]
      .filter((match) => !/^\s*(async )?(\([^)]*\)|\w+)\s*(:[^=]*)?=>/.test(match[3] ?? ""))
      .map((match) => match[2] ?? "")
      .filter((name) => name !== "state");
  }

  private parameters(body: string): string[] {
    const list = body.match(/^  (?:public )?constructor\(([\s\S]*?)\)\s*\{/m)?.[1] ?? "";
    return [...list.matchAll(/(?:^|,)\s*(?:public (?:readonly )?|readonly )(\w+)/g)].map((match) => match[1] ?? "");
  }

  openFields(text: string): string[] {
    return this.bodies(text).flatMap((body) => [...this.declared(body), ...this.parameters(body)]);
  }
}
