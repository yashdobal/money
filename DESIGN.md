# UI/UX & Fluid Design Guidelines

## Design Dials (Adjust per screen)
- DESIGN_VARIANCE: 6/10 (Avoid generic centered hero/card grids; use intentional asymmetry, split views, or clean editorial hierarchy)
- MOTION_INTENSITY: 7/10 (Prioritize fluid, tactile motion)
- VISUAL_DENSITY: 4/10 (Generous breathing room; use subtle 1px borders and spacing instead of heavy drop-shadow cards)

## Core Aesthetic Rules
1. **Plan Before Coding:** Before writing UI code, output a brief design spec: (a) Palette with named hex codes, (b) Typography pairing, (c) Layout structure, and (d) Key state transitions.
2. **Avoid "AI Slop" Defaults:**
   - NEVER use Inter, Roboto, or Arial. Use distinctive pairings (e.g., Geist, Satoshi, Cabinet Grotesk, Plus Jakarta Sans, or Instrument Serif for display).
   - NEVER default to generic purple/indigo gradients on white backgrounds. Commit to a high-contrast, cohesive theme (e.g., warm paper/stone, deep slate, or high-craft monochrome with one sharp accent).
   - Avoid cookie-cutter grids of identical rounded cards with heavy drop shadows.
3. **Fluid Motion & Micro-Interactions:**
   - Use spring physics (e.g., Framer Motion / Motion library for React, or cubic-bezier transitions in CSS) for drawers, modals, tabs, and list reordering—never abrupt linear snaps.
   - Orchestrate one smooth, staggered entrance reveal (`animation-delay`) on page load rather than scattered, distracting animations everywhere.
   - Every interactive element must have distinct hover, active (`scale-[0.98]`), and focus-visible states.
   - Always build smooth skeleton loaders, empty states, and optimistic UI updates so the app feels instantaneous.
4. **Spatial & Mobile Ergonomics:**
   - Keep input font sizes ≥ 16px to prevent mobile auto-zoom.
   - Place primary actions within thumb/cursor reach and maintain strict 4px/8px spacing multiples.
