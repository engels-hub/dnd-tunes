// query syntax: setting:crypt  -vocals:yes  mood:eerie|mood:ominous  energy<0.4  tempo>120  free text
export function parseQuery(q: string) {
  const out: {all: string[]; any: string[]; none: string[]; text: string; cluster?: number; [bound: string]: unknown} = {all: [], any: [], none: [], text: ""};
  const text: string[] = [];
  for (const tok of q.match(/"[^"]*"|\S+/g) || []) {
    const num = /^(energy|valence|tempo|instrumentalness|acousticness|danceability|aggressive|relaxed|instrumental)([<>])=?([\d.]+)$/.exec(tok);
    if (num) out[`${num[1]}_${num[2] === "<" ? "max" : "min"}`] = +num[3];
    else if (tok.startsWith("-") && tok.includes(":")) out.none.push(tok.slice(1));
    else if (tok.includes("|")) out.any.push(...tok.split("|").filter(Boolean));
    else if (tok.includes(":")) out.all.push(tok);
    else text.push(tok.replace(/"/g, ""));
  }
  out.text = text.join(" ");
  return out;
}
