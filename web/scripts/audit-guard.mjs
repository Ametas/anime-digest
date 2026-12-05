// Сторож зависимостей: `pnpm audit` с политикой проекта. Запуск: node scripts/audit-guard.mjs (нужна сеть: отчёт берётся у реестра).
//
// Политика:
// * то, что едет в браузер (`pnpm audit --prod`): падаем на любой находке уровня moderate и выше. Скомпрометированный пакет
//   выполнится как наш код, и CSP его не остановит (см. docs/web-design.md, §6.5);
// * всё дерево (инструменты разработки тоже): падаем на high и critical, остальное — предупреждение;
// * исключение — запись в scripts/audit-allow.json с причиной и сроком `until`. Срок вышел — падаем: нужно обновить пакет
//   или осознанно продлить запись. Запись без находки (уже исправлено) — предупреждение: её надо удалить.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const RANK = { info: 0, low: 1, moderate: 2, high: 3, critical: 4 };
const PROD_FAIL = 'moderate';
const ALL_FAIL = 'high';

/** Находки отчёта `pnpm audit --json`: [{ id, severity, pkg, title }]. */
export function advisories(report) {
  return Object.values(report?.advisories ?? {}).map((a) => ({
    id: a.github_advisory_id ?? String(a.id),
    severity: a.severity,
    pkg: a.module_name,
    title: a.title,
  }));
}

/**
 * Решает по двум отчётам и списку разрешений.
 * @param {{prod: object, all: object}} reports
 * @param {{id: string, until: string, reason?: string}[]} allow
 * @param {Date} now
 */
export function evaluate({ prod, all }, allow, now = new Date()) {
  const failures = [];
  const warnings = [];
  const byId = new Map(allow.map((a) => [a.id, a]));
  const used = new Set();

  const judge = (list, scope, failFrom) => {
    for (const adv of list) {
      const label = `${scope}: ${adv.pkg} ${adv.id} (${adv.severity}) ${adv.title}`;
      const entry = byId.get(adv.id);
      if (entry) {
        used.add(adv.id);
        if (new Date(`${entry.until}T23:59:59Z`) < now) failures.push(`${label}: срок разрешения истёк ${entry.until} (${entry.reason ?? 'без причины'}): обновите пакет или продлите запись осознанно`);
        else warnings.push(`${label}: разрешено до ${entry.until}`);
      } else if ((RANK[adv.severity] ?? 0) >= RANK[failFrom]) failures.push(label);
      else warnings.push(label);
    }
  };
  judge(advisories(prod), 'в бандле', PROD_FAIL);
  judge(advisories(all).filter((a) => !advisories(prod).some((p) => p.id === a.id)), 'инструменты', ALL_FAIL);

  for (const entry of allow) if (!used.has(entry.id)) warnings.push(`запись ${entry.id} в audit-allow.json больше не нужна: находки нет, удалите её`);
  return { failures, warnings };
}

function fetchReport(args) {
  const run = spawnSync('pnpm', ['audit', ...args, '--json'], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  // `pnpm audit` выходит с ненулевым кодом, когда находки есть: отчёт разбираем всё равно.
  try {
    return JSON.parse(run.stdout);
  } catch {
    return null;
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const allow = JSON.parse(readFileSync(new URL('./audit-allow.json', import.meta.url), 'utf8')).allow;
  const prod = fetchReport(['--prod']);
  const all = fetchReport([]);
  if (!prod || !all) {
    console.error('audit-guard: не удалось получить отчёт pnpm audit (нет сети или реестр не отвечает). Проверка не выполнена.');
    process.exit(2);
  }
  const { failures, warnings } = evaluate({ prod, all }, allow);
  for (const w of warnings) console.warn(`audit-guard: предупреждение: ${w}`);
  if (failures.length > 0) {
    console.error('audit-guard: найдены уязвимые зависимости:\n' + failures.map((f) => `  - ${f}`).join('\n'));
    process.exit(1);
  }
  console.log(`audit-guard: уязвимостей вне разрешённых нет (${advisories(prod).length} в бандле, ${advisories(all).length} во всём дереве)`);
}
