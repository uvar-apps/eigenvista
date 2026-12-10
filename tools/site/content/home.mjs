import { connectorPlatforms, release } from "../release.mjs";
import { application } from "../application.mjs";
import { surfaceAoComparison } from "./surface-ao.mjs";
import { workspaceFigure } from "./workspace.mjs";

export default [
  {
    file: "index.html",
    title: "Molecular structures and quantum chemistry, in view",
    section: "home",
    number: "00",
    description:
      "Explore molecular orbitals and electron density, customize surfaces with live shaders, and inspect large molecular structures in EigenVista.",
    body: `
<section class="hero">
  <div class="hero-copy">
    <p class="eyebrow">Orbitals / electron density / custom shaders / AI-enabled</p>
    <h1>Quantum<br>chemistry.<br><span class="outline-type">In view.</span></h1>
    <p class="lede">Explore the field. Reveal the molecule. Shape the view with custom surface shaders and live controls.</p>
    <div class="notice" data-current-development>${application.status === "published" ? `<strong>${release.version} · Available for ${release.windows ? "Mac, Linux and Windows" : release.linux ? "Mac and Linux" : "Mac"}.</strong> ${release.windows?.aiConnector ? `Windows now includes the <a href="ai-install.html#windows-launcher">AI connector</a> and <a href="reference-inspection.html#analysis-csv">analysis CSV export</a>.` : `Map electrostatic potential onto an electron-density surface and see the molecule through translucent Phong shading. <a href="tutorials-electrostatic-potential.html">Make the salicylic acid figure →</a>`}` : `<strong>${application.version} · Unreleased test build.</strong> The Windows AI connector and analysis CSV export are being prepared for release. The published downloads below are version ${release.version}. <a href="tutorials-electrostatic-potential.html">Read the tutorial →</a>`}</div>
    <p><strong><a href="ai.html"><span aria-hidden="true">✦ </span>AI-enabled viewing →</a></strong><br>Ask your coding agent to explore molecules, prepare surfaces and export figures.<br><span class="small">Included in EigenVista ${release.version} for ${connectorPlatforms}.</span></p>
    <p><strong><a href="https://uvar-apps.github.io/eigenvista-education/">EigenVista Education</a></strong> offers video tutorials and downloadable research examples for the GUI and AI connector.</p>
    <div class="actions"><a class="button primary" href="${release.base}${release.stem}.zip">Download for Mac <span aria-hidden="true">↗</span></a>${release.linux ? `<a class="button" href="${release.base}${release.linux.stem}.tar.gz">Download for Linux <span aria-hidden="true">↗</span></a>` : ""}${release.windows ? `<a class="button" href="${release.base}${release.windows.installer}">Download for Windows <span aria-hidden="true">↗</span></a>` : ""}<a class="button" href="surface-shaders.html">Explore surface shaders <span aria-hidden="true">→</span></a></div>
    <p class="small">Published downloads: v${release.version} · Apple Silicon Mac${release.linux ? " / Linux x86_64" : ""}${release.windows ? " / Windows 11 x64" : ""} · Experimental preview<br>Mac: ad-hoc signed; not notarized.${release.linux ? " Linux: tested on CachyOS; check the runtime requirements." : ""} <a href="install.html">Installation notes</a></p>
  </div>
  <figure class="hero-image plate">
    <div class="plate-label"><span>01 / X-RAY SURFACE SHADER</span><span>C₇H₁₀</span></div>
    <a href="assets/media/quantum-xray.webp"><img src="assets/media/quantum-xray.webp" alt="A luminous electron-density envelope surrounds a bicyclic carbon cage, with its atoms visible through an X-ray surface shader" fetchpriority="high"></a>
    <figcaption>Electron density at 0.04 electrons/bohr³ on a 256³ grid. The X-ray shader reveals the 17-atom framework inside the surface. <a href="surface-shaders.html">Make this view →</a></figcaption>
  </figure>
</section>
<div class="format-strip" aria-label="Supported file families"><span>MOLDEN</span><span>PDB</span><span>mmCIF / BCIF</span><span>XYZ</span><span>CUBE</span><span>.EIGENVISTA</span></div>
<section class="section-block" id="quantitative-workspace" aria-labelledby="quantitative-workspace-title">
  <div class="section-heading"><p class="eyebrow">Four tabs / one workspace</p><h2 id="quantitative-workspace-title">Read the field.<br>Keep the numbers.</h2><p class="lede">A true plane through the HOMO, with signed values, contours and a numerical colorbar. Choose Fields → Quantitative field inspection to probe a point, sample a section or plot a bond profile.</p></div>
  ${workspaceFigure("homo-analysis-right", "Four tabs inside the right-hand Tools pane beside a signed HOMO plane with contour lines and its numerical amplitude key", "The C₇H₁₀ HOMO sampled on a real plane. Blue and red encode the sign of orbital amplitude ψ, not charge; the key spans −0.06 to +0.06 bohr⁻³ᐟ². Total electron density is a separate nonnegative field.")}
  <p>Move the 480 px pane left or right, resize it, and collapse or reorder familiar widgets inside Molecule, Fields, Surfaces and Appearance. Hide Tools to reclaim the scene, or use Zen for a minimal view with the field's numerical key still visible.</p>
  <div class="actions"><a class="button primary" href="tutorials-quantitative-fields.html">Make a quantitative section →</a><a class="button" href="reference.html#workspace">Tour the new workspace →</a></div>
</section>
<section class="section-block" id="shader-demo" aria-labelledby="shader-demo-title">
  <div class="section-heading"><p class="eyebrow">Watch / 30 seconds</p><h2 id="shader-demo-title">One density.<br>Three ways to see it.</h2><p class="lede">From a solid molecular envelope to X-ray transparency and a moving clipping boundary. Watch the controls redraw the same density mesh.</p></div>
  <figure class="plate demo-figure">
    <video controls playsinline preload="none" width="1920" height="1080" poster="assets/social/eigenvista-demo-poster.webp" aria-label="EigenVista density and live surface shader demonstration" aria-describedby="shader-demo-caption">
      <source src="assets/social/eigenvista-shaders.mp4" type="video/mp4">
      <track kind="captions" src="assets/social/eigenvista-shaders.vtt" srclang="en" label="English captions">
      <p><a href="assets/social/eigenvista-shaders.mp4">Download the shader demonstration (MP4)</a>.</p>
    </video>
    <figcaption id="shader-demo-caption">Actual EigenVista 0.7.2 recording. The C₇H₁₀ electron density is sampled on a 256³ grid at 0.04 electrons/bohr³. Changing opacity and clipping parameters reuses that mesh. English narration with captions; a text description is available below.</figcaption>
  </figure>
  <details class="demo-transcript"><summary>Read the demonstration description</summary><p>The solid density envelope surrounds the bicyclic hydrocarbon. Applying the X-ray shader reveals the atoms beneath; adjusting <strong>maxOpacity</strong> changes the transparency immediately. The clipping shader then removes the part of the envelope beyond a boundary. Changing <strong>zmax</strong> moves that boundary through the surface and exposes the molecular framework. The underlying density and isovalue remain the same throughout.</p></details>
  <div class="actions"><a class="button primary" href="surface-shaders.html">Recreate these views →</a><a class="button" href="assets/social/eigenvista-shaders.mp4" download="EigenVista-shaders.mp4">Download video ↓</a></div>
</section>
<section class="section-block">
  <div class="section-heading"><p class="eyebrow">01 / Explore</p><h2>From the calculation.<br>Into the scene.</h2></div>
  <div class="feature-grid">
    <article><span class="index">[01]</span><h3>Choose the orbital</h3><p>Browse orbital energies, occupations and spin. Inspect signed isosurfaces, explore a volume, or compare fields from a Molden file.</p><a href="reference-fields.html">Orbitals and density →</a></article>
    <article><span class="index">[02]</span><h3>Make the surface yours</h3><p>Load a custom shader and tune its controls as you look. Reveal an interior with X-ray opacity, clip a surface, or change its lighting.</p><a href="surface-shaders.html">Surface shaders →</a></article>
    <article><span class="index">[03]</span><h3>Read the molecule</h3><p>Move between atomic detail and protein cartoons. Color by element or chain, isolate a region, and use ambient occlusion to reveal depth in dense structures.</p><a href="reference-structures.html">Molecular representations →</a></article>
  </div>
</section>
<section class="section-block split-story">
  <figure class="plate"><div class="plate-label"><span>02 / CLIPPING SHADER</span><span>THE SAME DENSITY</span></div><a href="assets/media/quantum-clipped.webp"><img src="assets/media/quantum-clipped.webp" alt="A clipping shader opens the C7H10 density surface to expose the carbon cage inside" loading="lazy"></a><figcaption>The same 0.04 electrons/bohr³ density surface, opened with a clipping shader. Adjust the boundary with a live parameter.</figcaption></figure>
  <div><p class="eyebrow">02 / Custom surface shaders</p><h2>One surface.<br>Your way in.</h2><p>Change the lighting, reveal the framework through a translucent envelope, or move a clipping boundary through the molecule. Shader parameters redraw the existing mesh immediately.</p><p>Start with the supplied presets. Load the vertex and fragment files, then adjust the controls in <strong>Surface shader</strong>. Save a parameter file when you find a look you want to use again.</p><a class="button primary" href="surface-shaders.html">Try the shader presets →</a></div>
</section>
<section class="section-block split-story">
  <figure class="plate"><div class="plate-label"><span>03 / FRONTIER ORBITALS</span><span>MO 27 / LUMO</span></div><a href="assets/media/quantum-lumo.webp"><img src="assets/media/quantum-lumo.webp" alt="Opposite signed lobes of the C7H10 LUMO surround its three-dimensional carbon framework" loading="lazy"></a><figcaption>The C₇H₁₀ LUMO (MO 27), with signed isosurfaces at ±0.03 bohr<sup>−3/2</sup>. The two colors identify the sign of the orbital amplitude.</figcaption></figure>
  <div><p class="eyebrow">03 / Molecular orbitals</p><h2>Follow the lobes.<br>Compare the orbitals.</h2><p>Choose among the 118 orbitals in this bicyclic hydrocarbon example. Compare the HOMO and LUMO, inspect their nodal structure, and switch between a saved mesh and a volume preview.</p><p>Generate a fine grid when you want a detailed surface. Calculations run in the background, with progress and cancellation available while you explore the scene.</p><a class="button" href="tutorials-orbitals.html">Explore the orbital workflow →</a></div>
</section>
<section class="section-block ao-feature">
  <div class="section-heading"><p class="eyebrow">04 / Large molecular structures</p><h2>Find the folds.</h2><p class="lede">Ambient occlusion brings contacts, recesses and broad cavities into view. Try the Pastel palette for atoms and bonds, or <a href="tutorials-molecular-surfaces.html#surface-ao">shade an opaque SES or SAS</a> with its own controls.</p></div>
  <figure class="comparison" data-comparison>
    <div class="comparison-images">
      <div class="comparison-before"><img src="assets/media/1aon-ao-off.webp" width="1200" height="900" alt="1AON with ambient occlusion off, using normal molecular shading" loading="lazy"><span class="image-label">AO OFF</span></div>
      <div class="comparison-after"><img src="assets/media/1aon-ao-on.webp" width="1200" height="900" alt="The same 1AON view with ambient occlusion on and matte Lambert shading" loading="lazy"><span class="image-label">AO ON</span></div>
    </div>
    <div class="comparison-control" hidden><label for="home-ao">Reveal ambient occlusion</label><input id="home-ao" type="range" min="0" max="100" value="50"><output for="home-ao">50%</output></div>
    <figcaption>1AON: 58,870 atoms, with the same camera, structure and MatterViz Pastel element palette. Off uses normal shading; On uses Lambert + SSAO. <a href="tutorials-ao.html">Recreate this view →</a></figcaption>
  </figure>
</section>
<section class="section-block ao-feature" id="ses-ao">
  <div class="section-heading"><h2>SES ambient occlusion</h2><p class="lede">Bring out pockets and clefts on the solvent-excluded surface of the same 1AON complex. <a href="tutorials-molecular-surfaces.html#surface-ao">Try it on a molecular surface →</a></p></div>
  ${surfaceAoComparison("home-ses-ao")}
</section>
<section class="section-block split-story">
  <figure class="plate"><div class="plate-label"><span>05 / A CONVERSATION WITH THE VIEWER</span><span>RECORDED SESSION</span></div><a href="ai-tutorial-orbitals.html"><img src="assets/media/ai-session-xray.webp" alt="Smooth signed HOMO surfaces rendered with the X-ray shader during a recorded prompt-driven EigenVista session" loading="lazy"></a><figcaption>An actual external-agent session: the C₇H₁₀ HOMO at ±0.03 bohr<sup>−3/2</sup>, refined from 64³ to 128³ and styled with the X-ray preset.</figcaption></figure>
  <div><p class="eyebrow">05 / AI-assisted viewing</p><h2>Ask for the view.<br>Inspect the result.</h2><p>Use Codex, Claude Code, Pi, OpenCode or another coding agent to open molecular data, find orbitals, prepare surfaces and export figures. You describe the task in your agent's chat while EigenVista shows the result.</p><p>EigenVista ${release.version} for ${connectorPlatforms} includes its prebuilt connection helper, launcher, examples and agent instructions. No source checkout or compiler is needed for the binary setup.</p><div class="actions"><a class="button primary" href="ai.html">Meet the AI connector →</a><a class="button" href="ai-tutorial-orbitals.html">Follow a real session →</a></div></div>
</section>
<section class="closing-band"><p class="eyebrow">From data to figure</p><h2>Keep the result.<br>Share the view.</h2><p>Save molecular data and generated meshes together in an .eigenvista document. Export the current view as a PNG, including a transparent-background option for figures and presentations.</p><div class="actions"><a class="button primary" href="install.html">Install EigenVista →</a><a class="button" href="tutorials.html">Choose a tutorial →</a><a class="button" href="gallery.html">Browse the gallery →</a></div></section>
`,
  },
];
