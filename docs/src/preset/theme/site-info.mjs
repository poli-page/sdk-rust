/*
 * What `Header.astro` knows about the 19 SDK and integration sites:
 * the sites themselves, which one this build is, and the version its changelog names.
 * A plain ES module with only `node:` imports, as `with-theme.js` is.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const PAGES = 'https://poli-page.github.io';

/** `[repo, name, package]` of the 8 SDKs and the 11 integrations, in the order the switcher lists them. */
const SDKS = [
	['sdk-node', 'Node.js', '@poli-page/sdk'],
	['sdk-python', 'Python', 'poli-page'],
	['sdk-php', 'PHP', 'poli-page/sdk'],
	['sdk-ruby', 'Ruby', 'poli-page'],
	['sdk-go', 'Go', 'github.com/poli-page/sdk-go'],
	['sdk-java', 'Java', 'page.poli:sdk'],
	['sdk-csharp', 'C#', 'PoliPage'],
	['sdk-rust', 'Rust', 'poli-page'],
];
const INTEGRATIONS = [
	['asp', 'ASP.NET Core', 'PoliPage.AspNetCore'],
	['django', 'Django', 'django-poli-page'],
	['fastapi', 'FastAPI', 'poli-page-fastapi'],
	['gin', 'Gin', 'github.com/poli-page/gin'],
	['laravel', 'Laravel', 'poli-page/laravel'],
	['nestjs', 'NestJS', '@poli-page/nestjs'],
	['nextjs', 'Next.js', '@poli-page/nextjs'],
	['rubyonrails', 'Rails', 'poli_page-rails'],
	['rocketrs', 'Rocket', 'poli-page-rocket'],
	['spring-boot', 'Spring Boot', 'page.poli:poli-page-spring-boot-starter'],
	['symfony', 'Symfony', 'poli-page/symfony'],
];

const toSite =
	(kind) =>
	([repo, name, pkg]) => ({
		repo,
		name,
		pkg,
		kind,
		url: `${PAGES}/${repo}/`,
	});

export const SITES = {
	sdks: SDKS.map(toSite('SDK')),
	integrations: INTEGRATIONS.map(toSite('integration')),
};

/** The site a build is, from the `base` path it is served under (`/gin/` is `gin`). */
export function currentSite(base) {
	const repo = base.replace(/^\/+|\/+$/g, '');
	const site = [...SITES.sdks, ...SITES.integrations].find((s) => s.repo === repo);
	if (!site) throw new Error(`base "${base}" is not the path of one of the 19 SDK sites`);
	return site;
}

/**
 * The version of the first `## [x.y.z]` heading of the site repository's `CHANGELOG.md`
 * (`[Unreleased]` is no version). A site builds from its `docs/` folder, so the
 * changelog sits one level up from the working directory.
 */
export function changelogVersion() {
	const path = join(process.cwd(), '..', 'CHANGELOG.md');
	let changelog;
	try {
		changelog = readFileSync(path, 'utf8');
	} catch {
		throw new Error(`${path} is missing: the site reads its version from it`);
	}
	const version = changelog.match(/^##\s+\[(\d+\.\d+\.\d+[^\]\s]*)\]/m)?.[1];
	if (!version) throw new Error(`${path} has no "## [x.y.z]" heading`);
	return version;
}
