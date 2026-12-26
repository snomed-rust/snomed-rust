import { crates } from './crates.js';
import workspace from './generated/workspace.json';

export type FaqItem = { question: string; answer: string };

export const faqs: ReadonlyArray<FaqItem> = [
	{
		question: 'Does snomed-rust include or distribute SNOMED CT release files?',
		answer:
			'No. This repository contains code only and ships no SNOMED CT content. RF2 release files are licensed material distributed by SNOMED International and national release centres (such as the NLM in the United States), obtained separately under your own Affiliate license.'
	},
	{
		question: 'Is snomed-rust affiliated with or certified by SNOMED International?',
		answer:
			'No. SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International Health Terminology Standards Development Organisation (IHTSDO). Use of the trademarks does not constitute endorsement of this product by IHTSDO. This project is an independent work: it is not affiliated with, endorsed by, or certified by SNOMED International, and it ships no SNOMED CT content.'
	},
	{
		question: 'What runtime dependencies do the published Rust crates require?',
		answer:
			'None beyond the Rust standard library for the libraries. All ten published crates (snomed, snomed-core, snomed-rf2, snomed-store, snomed-ecl, snomed-fhir, snomed-owl, snomed-classify, snomed-fake, and snomed-cli) forbid unsafe code (#![forbid(unsafe_code)]); the libraries have zero external dependencies, and snomed-cli, which installs the snomed binary, depends only on clap. Criterion benchmarks and libFuzzer targets live in separate packages outside the Cargo workspace.'
	},
	{
		question: 'Which SNOMED CT specifications and operations are implemented?',
		answer:
			'The workspace implements RF2 Full, Snapshot, and Delta parsing (core components, concrete values, alternate identifiers, and 18 reference set patterns), SCTID Verhoeff check-digit validation, deterministic in-memory snapshot and point-in-time history stores, Expression Constraint Language (ECL) parsing and evaluation, FHIR terminology service building blocks ($lookup, $subsumes, and $expand), OWL 2 functional-syntax axiom parsing, and EL-profile subsumption classification with necessary normal form generation.'
	},
	{
		question: 'Can I run the snomed CLI in an OCI container with Podman?',
		answer:
			'Yes. The repository includes a digest-pinned Containerfile and rootless Podman tooling that build a static musl FROM scratch OCI image (non-root UID:GID 65532:65532, no shell, and zero Docker or Google dependencies). Releases publish portable .oci.tar archives with SPDX and CycloneDX SBOMs, SLSA v1.0 provenance, and Trivy coverage and policy gating.'
	},
	{
		question: 'What licenses is snomed-rust offered under?',
		answer:
			"The Rust workspace is offered under any one of seven licenses at the recipient's option: MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0."
	}
];

const spdxLicenseUrls = [
	'https://spdx.org/licenses/MIT.html',
	'https://spdx.org/licenses/Apache-2.0.html',
	'https://spdx.org/licenses/BSD-3-Clause.html',
	'https://spdx.org/licenses/GPL-2.0-only.html',
	'https://spdx.org/licenses/GPL-3.0-only.html',
	'https://spdx.org/licenses/OGL-UK-3.0.html',
	'https://spdx.org/licenses/CC-BY-SA-4.0.html'
];

export const schemaJsonLd = {
	'@context': 'https://schema.org',
	'@graph': [
		{
			'@type': 'SoftwareSourceCode',
			'@id': 'https://snomed-rust.github.io/#software',
			name: 'snomed-rust',
			alternateName: 'snomed — SNOMED CT for Rust',
			description:
				'A local-first Rust workspace for SNOMED CT: RF2 release file parsing, SCTID validation, deterministic in-memory snapshot and history stores, ECL queries, FHIR terminology service building blocks, OWL 2 functional-syntax axiom parsing, and EL-profile subsumption classification with necessary normal form generation, plus seeded fictional fake releases and the snomed command-line tool — the libraries with zero external dependencies.',
			url: 'https://snomed-rust.github.io/',
			codeRepository: workspace.repository,
			programmingLanguage: 'Rust',
			runtimePlatform: `Rust ${workspace.rustVersion}+ (libraries: zero external dependencies)`,
			version: workspace.version,
			license: spdxLicenseUrls,
			author: {
				'@type': 'Person',
				name: 'Joel Parker Henderson',
				url: 'https://orcid.org/0009-0000-4681-282X'
			},
			keywords: [
				'SNOMED CT',
				'RF2',
				'SCTID',
				'ECL',
				'FHIR',
				'OWL',
				'classification',
				'Rust',
				'Podman',
				'OCI container',
				'healthcare',
				'terminology'
			],
			hasPart: crates.map((c) => ({
				'@type': 'SoftwareSourceCode',
				name: c.name,
				description: c.purpose,
				version: workspace.version,
				codeRepository: workspace.repository,
				url: `https://crates.io/crates/${c.name}`
			}))
		},
		{
			'@type': 'FAQPage',
			'@id': 'https://snomed-rust.github.io/#faq',
			url: 'https://snomed-rust.github.io/#faq-heading',
			mainEntity: faqs.map((item) => ({
				'@type': 'Question',
				name: item.question,
				acceptedAnswer: {
					'@type': 'Answer',
					text: item.answer
				}
			}))
		}
	]
};

export const schemaJsonLdScript =
	'<script type="application/ld+json">' +
	JSON.stringify(schemaJsonLd).replace(/</g, '\\u003c') +
	'</' +
	'script>';
