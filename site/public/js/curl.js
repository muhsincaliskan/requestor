const HEADER_FLAGS = new Set(["-H", "--header"]);
const METHOD_FLAGS = new Set(["-X", "--request"]);
const BODY_FLAGS = new Set(["-d", "--data", "--data-raw", "--data-binary", "--data-ascii", "--data-urlencode", "--json"]);
const FORM_FLAGS = new Set(["-F", "--form", "--form-string"]);
const HEAD_FLAGS = new Set(["-I", "--head"]);
const QUERY_FLAGS = new Set(["-G", "--get"]);
const SHORTHAND_HEADERS = { "-A": "User-Agent", "--user-agent": "User-Agent", "-b": "Cookie", "--cookie": "Cookie", "-e": "Referer", "--referer": "Referer" };
const IGNORED_WITH_VALUE = new Set(["-o", "--output", "-u", "--user", "-x", "--proxy", "-m", "--max-time", "--connect-timeout", "--cert", "--key", "--cacert", "-w", "--write-out", "--retry"]);
const LONG_WITH_VALUE = /^(--[\w-]+)=([\s\S]*)$/;
const SHORT_WITH_VALUE = "XHdAbeFouxmw";
const BARE_ESCAPE = /\\([\s\S])/g;
const QUOTED_ESCAPE = /\\(["\\$`\n])/g;
const WORD = /(?:\\[\s\S]|'[^']*'?|"(?:\\[\s\S]|[^"\\])*"?|[^\s'"\\]|\\$)+/g;
const WORD_PIECE = /'([^']*)'?|"((?:\\[\s\S]|[^"\\])*)"?|((?:\\[\s\S]|[^\s'"\\])+)/g;
const CONTINUATION = "\\\n";

function unquote(word) {
  return [...word.matchAll(WORD_PIECE)]
    .map(([, single, double, bare]) =>
      single ?? double?.replace(QUOTED_ESCAPE, (_, next) => (next === "\n" ? "" : next)) ??
      bare.replace(BARE_ESCAPE, (_, next) => (next === "\n" ? "" : next)))
    .join("");
}

function wordsOf(text) {
  return [...text.matchAll(WORD)]
    .filter(([word]) => word !== CONTINUATION)
    .map((match) => ({ text: unquote(match[0]), start: match.index, end: match.index + match[0].length }));
}

function roleOf(flag) {
  if (METHOD_FLAGS.has(flag)) return "method";
  if (HEADER_FLAGS.has(flag) || flag in SHORTHAND_HEADERS) return "header";
  if (BODY_FLAGS.has(flag)) return "body";
  if (FORM_FLAGS.has(flag)) return "form";
  return IGNORED_WITH_VALUE.has(flag) ? "ignored" : null;
}

function flagsOf({ text, start, end }) {
  const long = text.match(LONG_WITH_VALUE);
  if (long) return [{ flag: long[1], value: long[2], start, end }];
  if (!/^-[^-]/.test(text)) return [{ flag: text, start, end }];
  const letters = [...text.slice(1)];
  const last = letters.findIndex((letter) => SHORT_WITH_VALUE.includes(letter));
  const switches = letters.slice(0, last < 0 ? undefined : last).map((letter) => ({ flag: `-${letter}`, start, end }));
  if (last < 0) return switches;
  const value = letters.slice(last + 1).join("") || undefined;
  return [...switches, { flag: `-${letters[last]}`, value, start, end }];
}

function toArguments(words) {
  const found = [];
  const remaining = [...words];
  while (remaining.length) {
    const word = remaining.shift();
    if (!word.text.startsWith("-")) {
      found.push({ role: "url", flag: "", value: word.text, start: word.start, end: word.end });
      continue;
    }
    for (const option of flagsOf(word)) {
      const role = roleOf(option.flag);
      const next = role && option.value === undefined ? remaining.shift() : null;
      found.push({ ...option, role, value: option.value ?? next?.text ?? "", end: next?.end ?? option.end });
    }
  }
  return found;
}

function splitPair(text, separator) {
  const position = text.indexOf(separator);
  return position < 0 ? [text, ""] : [text.slice(0, position).trim(), text.slice(position + 1).trim()];
}

function headerFrom({ flag, value }) {
  return flag in SHORTHAND_HEADERS ? [SHORTHAND_HEADERS[flag], value] : splitPair(value, ":");
}

function splitQuery(address) {
  const mark = address.indexOf("?");
  if (mark < 0) return { url: address, query: [] };
  const query = [...new URLSearchParams(address.slice(mark + 1).split("#")[0])];
  return { url: address.slice(0, mark), query };
}

function methodOf(found) {
  const named = found.findLast(({ role }) => role === "method")?.value;
  if (named) return named.toUpperCase();
  if (found.some(({ flag }) => HEAD_FLAGS.has(flag))) return "HEAD";
  if (found.some(({ flag }) => QUERY_FLAGS.has(flag))) return "GET";
  return found.some(({ role }) => role === "body" || role === "form") ? "POST" : "GET";
}

function toMark({ role, start, end }) {
  return { role: role === "form" ? "body" : role, start, end };
}

export function parseCurl(text) {
  const [command, ...words] = wordsOf(text);
  if (command?.text !== "curl") return null;
  const found = toArguments(words);
  const valuesOf = (wanted) => found.filter(({ role }) => role === wanted).map(({ value }) => value);
  const [address] = valuesOf("url");
  if (!address) return null;
  const { url, query } = splitQuery(address);
  const data = valuesOf("body").join("&");
  const dataInQuery = found.some(({ flag }) => QUERY_FLAGS.has(flag));
  return {
    method: methodOf(found),
    url,
    query: dataInQuery ? [...query, ...new URLSearchParams(data)] : query,
    headers: found.filter(({ role }) => role === "header").map(headerFrom),
    body: dataInQuery ? "" : data,
    form: valuesOf("form").map((field) => splitPair(field, "=")),
    marks: found.filter(({ role }) => role && role !== "ignored").map(toMark),
  };
}

function grouped(pairs) {
  const values = {};
  for (const [key, value] of pairs) values[key] = key in values ? [values[key], value].flat() : value;
  return values;
}

export function echoOf({ method, url, query, headers, body, form }) {
  const echo = { method, url };
  if (query.length) echo.query = grouped(query);
  if (headers.length) echo.headers = grouped(headers);
  if (form.length) echo.form = grouped(form);
  if (!body) return echo;
  try { echo.json = JSON.parse(body); } catch { echo.body = body; }
  return echo;
}
