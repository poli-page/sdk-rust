#!/usr/bin/env node
/*
 * Fails when a file of the vendored theme differs from `STAMP.json`, is missing, or is
 * not listed there: a site runs it as its docs `prebuild` script, so an edit made in the
 * site's copy cannot go unnoticed. The fix is to rebuild the bundle in the poli-page
 * repository (`build:sdk-theme`) and copy it over.
 */
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = dirname(fileURLToPath(import.meta.url));
const STAMP = 'STAMP.json';

const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');

const { source, files } = JSON.parse(readFileSync(join(dir, STAMP), 'utf8'));

const problems = [];
for (const [name, hash] of Object.entries(files)) {
	const path = join(dir, name);
	if (!existsSync(path)) problems.push(`${name}: missing`);
	else if (sha256(path) !== hash) problems.push(`${name}: differs from the stamp`);
}
const onDisk = readdirSync(dir, { recursive: true })
	.filter((entry) => statSync(join(dir, entry)).isFile())
	.map((entry) => entry.split('\\').join('/'));
for (const name of onDisk) {
	if (name !== STAMP && !Object.hasOwn(files, name)) problems.push(`${name}: not in the stamp`);
}

if (problems.length > 0) {
	console.error(
		`check-stamp: the theme in ${dir} is not the bundle stamped at ${source}:\n` +
			problems.map((problem) => `  ${problem}`).join('\n') +
			'\nRebuild the bundle in the poli-page repository (build:sdk-theme) and copy it over.'
	);
	process.exit(1);
}
