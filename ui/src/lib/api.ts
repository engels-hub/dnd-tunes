/** Every button and every MCP tool goes through the same operations in the Rust binary. */
export async function api<T = any>(tool: string, args: object = {}): Promise<T> {
  const r = await fetch("/api/" + tool, {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(args)});
  const j = await r.json();
  if (!j.ok) throw new Error(j.error);
  return j.result;
}
