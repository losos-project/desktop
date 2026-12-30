// Node's HTTP server around the handler, which speaks fetch's Request and
// Response.

import { createServer, type Server } from "node:http";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import type { ReadableStream } from "node:stream/web";
import type { Handler } from "./handler.ts";

function headersOf(response: Response): Record<string, string> {
  const headers: Record<string, string> = {};
  response.headers.forEach((value, name) => (headers[name] = value));
  return headers;
}

export function listener(handle: Handler): Server {
  return createServer(async (incoming, outgoing) => {
    try {
      const headers = new Headers();
      for (const [name, value] of Object.entries(incoming.headers)) {
        if (typeof value === "string") headers.set(name, value);
      }
      const { method = "GET", url = "/" } = incoming;
      const hasBody = method !== "GET" && method !== "HEAD";
      const init: RequestInit & { duplex?: "half" } = { method, headers };
      if (hasBody) {
        init.body = Readable.toWeb(incoming) as BodyInit;
        init.duplex = "half";
      }
      // The host is not read; only the path says what is asked for.
      const response = await handle(new Request(new URL(url, "http://proxy"), init));
      outgoing.writeHead(response.status, headersOf(response));
      if (response.body) await pipeline(Readable.fromWeb(response.body as ReadableStream), outgoing);
      else outgoing.end();
    } catch (error) {
      // The client left, or the registry dropped the connection mid-answer.
      if (outgoing.headersSent) {
        outgoing.destroy();
        return;
      }
      // Nix treats a 502 as a miss and builds the path instead.
      outgoing.writeHead(502, { "content-type": "text/plain; charset=utf-8" });
      outgoing.end(`${(error as Error).message}\n`);
    }
  });
}
