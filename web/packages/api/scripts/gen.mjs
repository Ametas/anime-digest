// Делит contracts/openapi.yaml на публичную и админскую части и генерирует TS-типы (docs/web-design.md, §5).
// Админских путей и схем в site.gen.ts быть не должно: так админский клиент не попадает в бандл сайта.
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import openapiTS, { astToString } from 'openapi-typescript';
import { parse } from 'yaml';

const SPEC = fileURLToPath(new URL('../../../../contracts/openapi.yaml', import.meta.url));
const OUT = fileURLToPath(new URL('../src/', import.meta.url));
const ADMIN_PREFIXES = ['/v1/admin', '/v1/auth/admin'];

const isAdminPath = (path) => ADMIN_PREFIXES.some((p) => path === p || path.startsWith(`${p}/`));

/** Все `$ref` внутри значения. */
function refsOf(value, found = new Set()) {
  if (Array.isArray(value)) value.forEach((v) => refsOf(v, found));
  else if (value && typeof value === 'object') {
    for (const [k, v] of Object.entries(value)) {
      if (k === '$ref' && typeof v === 'string') found.add(v);
      else refsOf(v, found);
    }
  }
  return found;
}

/** Оставляет в `components` только то, до чего есть путь от оставшихся эндпоинтов. */
function pruneComponents(spec) {
  const comps = spec.components ?? {};
  const keep = new Set();
  const queue = [...refsOf(spec.paths)];
  while (queue.length) {
    const ref = queue.pop();
    if (keep.has(ref) || !ref.startsWith('#/components/')) continue;
    keep.add(ref);
    const [, , section, name] = ref.split('/');
    const node = comps[section]?.[name];
    if (node) refsOf(node).forEach((r) => queue.push(r));
  }
  const pruned = {};
  for (const [section, items] of Object.entries(comps)) {
    if (section === 'securitySchemes') { pruned[section] = items; continue; }
    const kept = Object.fromEntries(Object.entries(items).filter(([name]) => keep.has(`#/components/${section}/${name}`)));
    if (Object.keys(kept).length) pruned[section] = kept;
  }
  return { ...spec, components: pruned };
}

function pick(spec, admin) {
  const paths = Object.fromEntries(Object.entries(spec.paths).filter(([p]) => isAdminPath(p) === admin));
  return pruneComponents({ ...spec, paths });
}

async function emit(spec, file, title) {
  const ast = await openapiTS(spec);
  const header = `// ${title}\n// Файл создаёт \`make gen\` (web/packages/api/scripts/gen.mjs). Руками не правим.\n\n`;
  await writeFile(`${OUT}${file}`, header + astToString(ast));
}

const spec = parse(await readFile(SPEC, 'utf8'));
await mkdir(OUT, { recursive: true });
await emit(pick(spec, false), 'site.gen.ts', 'Публичный API для сайта (админских путей здесь нет).');
await emit(pick(spec, true), 'admin.gen.ts', 'Админский API для приложения администратора.');
console.log('api types: site.gen.ts, admin.gen.ts');
