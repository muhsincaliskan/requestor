import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../public");
const ORIGIN = "https://requestor.layernaut.com/";
const MAX_TITLE = 65;
const MAX_DESCRIPTION = 160;

const read = (path) => readFileSync(join(ROOT, path), "utf8");
const pages = ["", ...readdirSync(ROOT).filter((name) => existsSync(join(ROOT, name, "index.html"))).map((name) => `${name}/`)];
const only = (html, pattern) => {
  const found = [...html.matchAll(pattern)];
  assert.equal(found.length, 1, String(pattern));
  return found[0][1];
};

for (const page of pages) {
  const html = read(`${page}index.html`);

  test(`/${page} describes itself to search engines`, () => {
    assert.ok(only(html, /<title>(.*?)<\/title>/g).length <= MAX_TITLE);
    assert.ok(only(html, /<meta name="description" content="(.*?)"/g).length <= MAX_DESCRIPTION);
    assert.equal(only(html, /<link rel="canonical" href="(.*?)"/g), ORIGIN + page);
    only(html, /<h1>(.*?)<\/h1>/g);
    JSON.parse(only(html, /<script type="application\/ld\+json">([\s\S]*?)<\/script>/g));
  });

  test(`/${page} links only to files that exist`, () => {
    const local = [...html.matchAll(/(?:href|src)="(?!https?:|#)([^"]+)"/g)].map(([, link]) => link.split("#")[0]);
    for (const link of local) assert.ok(existsSync(join(ROOT, page, link)), link);
  });
}

test("the sitemap lists every page", () => {
  const listed = [...read("sitemap.xml").matchAll(/<loc>(.*?)<\/loc>/g)].map(([, address]) => address);
  assert.deepEqual(listed.sort(), pages.map((page) => ORIGIN + page).sort());
});
