<script lang="ts">
	import {
		Hero,
		HeroHeadline,
		ActionLink,
		Card,
		Tag,
		TagGroup,
		Alert,
		Separator,
		DataTable,
		DataTableHead,
		DataTableBody,
		DataTableRow,
		DataTableTH,
		DataTableTD
	} from '@lilydesignsystem/svelte-headless';
	import { page } from '$app/state';
	import { crates } from '#lib/crates.js';
	import workspace from '#lib/generated/workspace.json';
	import { faqs, schemaJsonLdScript } from '#lib/schema.js';

	const quickStart = `use snomed::prelude::*;

// Identify what a release file contains from its name.
let f = ReleaseFileName::parse("sct2_Concept_Snapshot_INT_20250801.txt")?;
assert_eq!(f.release_type, ReleaseType::Snapshot);

// Validate an SCTID, check digit and all.
let id = SctId::parse("22298006")?; // |Myocardial infarction|
assert_eq!(id.component_type(), Some(ComponentType::Concept));

// Stream typed records from any RF2 file.
let file = std::io::BufReader::new(std::fs::File::open("sct2_Concept_Snapshot_INT_20250801.txt")?);
let mut builder = SnapshotStore::builder();
for concept in Rf2Reader::<_, Concept>::new(file)? {
    builder.add_concept(concept?);
}`;

	const install = `# The snomed command
brew install snomed-rust/tap/snomed   # macOS, Linux
sudo apt install snomed               # Debian, Ubuntu (after adding the APT repo)
winget install snomed                 # Windows
cargo install snomed-cli              # any system with Rust

# The libraries: everything, or only the layers you need
cargo add snomed
cargo add snomed --no-default-features --features ecl`;
</script>

<svelte:head>
	<title>{page.data.title}</title>
	<meta
		name="description"
		content="A local-first Rust workspace for SNOMED CT: RF2 parsing, SCTID validation, hierarchy queries, ECL, FHIR terminology operations, OWL parsing, EL classification, and fictional fake releases — zero-dependency libraries."
	/>
	{@html schemaJsonLdScript}
</svelte:head>

<main id="content">
	<Hero>
		<div class="container">
			<HeroHeadline label="snomed">
				{#snippet media()}
					<TagGroup label="Project tags">
						<Tag label="Language">Rust</Tag>
						<Tag label="Domain">Healthcare terminology</Tag>
						<Tag label="License">Seven licenses, your choice</Tag>
					</TagGroup>
				{/snippet}
				<h1>SNOMED CT for Rust</h1>
				<p>
					A local-first Rust workspace for working with <a href="https://www.snomed.org/">SNOMED CT</a>,
					the international clinical terminology used in electronic health records: parse official
					RF2 release files, validate SCTIDs, build an in-memory snapshot store, run hierarchy and
					subsumption queries, evaluate ECL queries, answer FHIR terminology-service operations, parse
					OWL axioms, and classify them — all in libraries with zero external dependencies. No
					licence yet? <code>snomed fake</code> writes a fictional release to practise on.
				</p>
				<p>
					<a href={`${workspace.repository}/releases/tag/v${workspace.version}`}>Release {workspace.version}</a>
					· <a href={`${workspace.repository}/blob/v${workspace.version}/CHANGELOG.md`}>What changed</a>
					· Rust {workspace.rustVersion} or newer
				</p>
				<div class="cta-row">
					<ActionLink href="https://github.com/snomed-rust/snomed-rust">View on GitHub</ActionLink>
					<ActionLink class="secondary" href="https://github.com/snomed-rust/snomed-rust/blob/main/docs/tutorial.md">
						Read the tutorial
					</ActionLink>
				</div>
			</HeroHeadline>
		</div>
	</Hero>

	<section aria-labelledby="license-note-heading">
		<div class="container">
			<h2 id="license-note-heading" class="visually-hidden">License note</h2>
			<Alert type="warning" heading="License note">
				<p>
					This repository contains <strong>code only</strong>. SNOMED CT content (RF2 release files)
					is licensed material distributed by SNOMED International and national release centres
					(e.g. the NLM in the US); obtain it under your own affiliate license. Never commit release
					files here.
				</p>
			</Alert>
		</div>
	</section>

	<section aria-labelledby="crates-heading">
		<div class="container">
			<h2 id="crates-heading">Workspace layout</h2>
			<p>
				Ten crates, each scoped to one layer of the RF2 → store → ECL/FHIR/OWL pipeline. The
				<code>snomed</code> crate is a thin wrapper over the others, with one Cargo feature per layer.
			</p>
			<div class="table-scroll">
				<DataTable label="Crates in the snomed workspace">
					<DataTableHead>
						<DataTableRow>
							<DataTableTH scope="col">Crate</DataTableTH>
							<DataTableTH scope="col">Purpose</DataTableTH>
						</DataTableRow>
					</DataTableHead>
					<DataTableBody>
						{#each crates as crate (crate.name)}
							<DataTableRow>
								<DataTableTD>
									<a href={`https://github.com/snomed-rust/snomed-rust/tree/main/${crate.path}`}>
										<code>{crate.name}</code>
									</a>
								</DataTableTD>
								<DataTableTD>{crate.purpose}</DataTableTD>
							</DataTableRow>
						{/each}
					</DataTableBody>
				</DataTable>
			</div>
		</div>
	</section>

	<section aria-labelledby="install-heading">
		<div class="container">
			<h2 id="install-heading">Install</h2>
			<pre class="code-block" role="region" aria-label="Install commands"><code>{install}</code></pre>
			<p>
				The winget package is waiting for Microsoft's acceptance. Until then, Windows users can
				download an archive from the
				<a href="https://github.com/snomed-rust/snomed-rust/releases">releases page</a>.
			</p>
			<p>
				On Debian or Ubuntu, add the signed
				<a href="https://github.com/snomed-rust/apt">APT repository</a>
				(setup instructions in
				<a href="https://github.com/snomed-rust/snomed-rust/blob/main/INSTALL.md#debian-and-ubuntu-apt"><code>INSTALL.md</code></a>
				and
				<a href="https://github.com/snomed-rust/snomed-rust/tree/main/packaging/debian"><code>packaging/debian</code></a>),
				then run <code>sudo apt install snomed</code>.
			</p>
			<p>
				For containers, run the minimal <code>FROM scratch</code> OCI image with rootless Podman
				(portable <code>.oci.tar</code> release archives, no Docker or Google services required);
				see
				<a href="https://github.com/snomed-rust/snomed-rust/blob/main/docs/containers.md"><code>docs/containers.md</code></a>.
			</p>
		</div>
	</section>

	<section aria-labelledby="quick-start-heading">
		<div class="container">
			<h2 id="quick-start-heading">Quick start</h2>
			<!-- Not Lily's CodeBlock: 0.13 renders its own <pre> with an indent inside it. -->
			<pre class="code-block" role="region" aria-label="Rust quick start example"><code>{quickStart}</code></pre>
		</div>
	</section>

	<section aria-labelledby="fits-heading">
		<div class="container">
			<h2 id="fits-heading">Where this fits</h2>
			<p>
				The SNOMED CT software ecosystem spans several tiers: terminology servers exposing FHIR
				APIs, browsers for exploring hierarchies, authoring platforms such as Snow Owl for building
				national extensions, and <strong>local developer toolchains</strong> that turn raw RF2 data
				dumps into queryable structures on your own machine. This workspace targets that last tier —
				a typed, tested Rust foundation you can embed in CLIs, services, or analytics pipelines.
			</p>
			<Separator label="End of overview" />
			<div class="card-grid">
				<Card heading="Read the docs" headingLevel={3} href="https://github.com/snomed-rust/snomed-rust/blob/main/index.md">
					<p>Documentation map: spec / crate-README / agents layers, plus a worked example spanning five crates.</p>
				</Card>
				<Card heading="Follow the tutorial" headingLevel={3} href="https://github.com/snomed-rust/snomed-rust/blob/main/docs/tutorial.md">
					<p>A guided, runnable, six-step walkthrough you can run with <code>cargo run --example tutorial -p snomed</code>.</p>
				</Card>
				<Card heading="RF2 spec distillation" headingLevel={3} href="https://github.com/snomed-rust/snomed-rust/blob/main/spec/README.md">
					<p>A project-local distillation of the official RF2 Release File Specification — the normative reference for this codebase.</p>
				</Card>
			</div>
		</div>
	</section>

	<section aria-labelledby="faq-heading">
		<div class="container">
			<h2 id="faq-heading">Frequently asked questions</h2>
			<dl class="faq-list">
				{#each faqs as item (item.question)}
					<div class="faq-item">
						<dt>{item.question}</dt>
						<dd>{item.answer}</dd>
					</div>
				{/each}
			</dl>
		</div>
	</section>
</main>

<style>
	.visually-hidden {
		position: absolute;
		width: 1px;
		height: 1px;
		overflow: hidden;
		clip: rect(0 0 0 0);
		white-space: nowrap;
	}

	.faq-list {
		display: grid;
		gap: var(--space-5);
		margin: 0;
		max-width: 56rem;
	}

	.faq-item dt {
		font-weight: 700;
		margin-bottom: var(--space-2);
	}

	.faq-item dd {
		margin: 0;
		color: var(--color-text-muted);
	}
</style>
