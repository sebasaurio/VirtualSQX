// Bump incremental de la versión de la app.
// Incrementa el patch en src-tauri/tauri.conf.json y lo sincroniza en
// package.json. Úsalo con `npm run version:bump` o automático en `npm run build:app`.

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

function bumpPatch(version) {
  const parts = String(version).split(".").map(Number);
  if (parts.length < 3) return String(version);
  parts[2] = (parts[2] || 0) + 1;
  return parts.join(".");
}

function bumpJson(path, field) {
  const abs = join(root, path);
  const data = JSON.parse(readFileSync(abs, "utf8"));
  const next = bumpPatch(data[field]);
  data[field] = next;
  writeFileSync(abs, JSON.stringify(data, null, 2) + "\n");
  return next;
}

// La fuente de verdad es tauri.conf.json (la versión que muestra la app).
const newVersion = bumpJson("src-tauri/tauri.conf.json", "version");

// package.json se sincroniza con la misma versión.
{
  const abs = join(root, "package.json");
  const data = JSON.parse(readFileSync(abs, "utf8"));
  data.version = newVersion;
  writeFileSync(abs, JSON.stringify(data, null, 2) + "\n");
}

console.log(`Versión incrementada a ${newVersion}`);