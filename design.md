# Design System Inspired by Mintlify (Steamed Crab Theme)

## 1. Visual Theme & Atmosphere

Mintlify's website is a study in documentation-as-product design — a white, airy, information-rich surface that treats clarity as its highest aesthetic value. The page opens with a luminous white (`#F7FAFB`) background, deep sea (`#2F3E46`) text, and a signature crab red brand accent (`#D94F3D`) that signals energy and precision without dominating the palette. The overall mood is calm, confident, and engineered for legibility — a design system that whispers "we care about your developer experience" in every pixel.

The Inter font family carries the entire typographic load. At display sizes (40–64px), it uses tight negative letter-spacing (-0.8px to -1.28px) and semibold weight (600), creating headlines that feel focused and compressed like well-written documentation headers. Body text at 16–18px with 150% line-height provides generous reading comfort. Geist Mono appears exclusively for code and technical labels — uppercase, tracked-out, small — the voice of the terminal inside the marketing page.

What distinguishes this theme is its atmospheric gradient hero. A soft, cloud-like red-to-white gradient wash behind the hero content creates a sense of warmth and confidence — documentation that rises above the noise. Below the hero, the page settles into a disciplined alternation of white sections separated by subtle 5% opacity borders. Cards use generous padding (24px+) with large radii (16px–24px) and whisper-thin borders, creating containers that feel open rather than boxed.

**Key Characteristics:**
- Inter with tight negative tracking at display sizes (-0.8px to -1.28px) — compressed yet readable
- Geist Mono for code labels: uppercase, 12px, tracked-out, the terminal voice
- Brand red (`#D94F3D`) used sparingly — CTAs, hover states, focus rings, and accent touches
- Atmospheric gradient hero with cloud-like red-white wash
- Ultra-round corners: 16px for containers, 24px for featured cards, full-round (9999px) for buttons and pills
- Subtle 5% opacity borders (`rgba(0,0,0,0.05)`) creating barely-there separation
- 8px base spacing system with generous section padding (48px–96px)
- Clean near-white canvas (`#F7FAFB`) — no heavy backgrounds, depth through borders and whitespace alone

## 2. Color Palette & Roles

### Primary
- **Deep Sea Text** (`#2F3E46`): Primary text, headings, dark surfaces. A rich blue-gray that reads warmer than pure black.
- **Near White** (`#F7FAFB`): Page background — a barely-blue white that evokes clean seafood premium presentation.
- **Crab Red** (`#D94F3D`): The signature accent — CTAs, links on hover, focus rings, brand identity.

### Secondary Accents
- **Shell Orange** (`#F28C6B`): Hover states, highlights, subtle warm accents.
- **Seafoam Green** (`#8FD4C1`): Success states, positive indicators — the green of clean sea water.
- **Lime Seafood** (`#CDE77F`): Accent / freshness indicator — used very sparingly (5–10%).
- **Warm Amber** (`#F6C177`): Warning states, caution badges.
- **Info Blue** (`#5DA9E9`): Informational annotations, tag backgrounds.
- **Error Red** (`#C64535`): Destructive error states — darker crab red variant.

### Neutral Scale
- **Gray 900** (`#2F3E46`): Primary heading text, nav links. (Deep Sea)
- **Gray 700** (`#6B7C85`): Secondary text, descriptions, body copy.
- **Gray 500** (`#B0BEC5`): Tertiary text, muted labels, disabled states.
- **Gray 400** (`#B0BEC5`): Placeholder text, code annotations.
- **Gray 200** (`#DCE5E8`): Borders, dividers, card outlines.
- **Gray 100** (`#EEF5F7`): Subtle surface backgrounds, hover states.
- **Gray 50** (`#F7FAFB`): Near-white surface tint — the main page background.

### Interactive
- **Link Default** (`#2F3E46`): Links match text color, relying on underline/context.
- **Link Hover** (`#D94F3D`): Crab red on hover — `var(--color-brand)`.
- **Focus Ring** (`#D94F3D`): Crab red focus outline for inputs and interactive elements.

### Surface & Overlay
- **Card Background** (`#FFFFFF`): White cards on near-white background, separated by borders.
- **Alt Row / Section** (`#EEF5F7`): Subtle blue-gray tint for alternate rows or sections.
- **Border Subtle** (`rgba(0,0,0,0.05)`): 5% black opacity borders — the primary separation mechanism.
- **Border Medium** (`#DCE5E8`): Slightly stronger borders for interactive elements.
- **Input Border Focus** (`var(--color-brand)`): Crab red ring on focused inputs.

### Shadows & Depth
- **Card Shadow** (`rgba(0,0,0,0.03) 0px 2px 4px`): Barely-there ambient shadow for subtle lift.
- **Button Shadow** (`rgba(0,0,0,0.06) 0px 1px 2px`): Micro-shadow for button depth.
- **No heavy shadows**: The system relies on borders, not shadows, for depth.

## 3. Typography Rules

### Font Family
- **Primary**: `Inter`, with fallback: `Inter Fallback, system-ui, -apple-system, sans-serif`
- **Monospace**: `Geist Mono`, with fallback: `Geist Mono Fallback, ui-monospace, SFMono-Regular, monospace`

### Hierarchy

| Role | Font | Size | Weight | Line Height | Letter Spacing | Notes |
|------|------|------|--------|-------------|----------------|-------|
| Display Hero | Inter | 64px (4.00rem) | 600 | 1.15 (tight) | -1.28px | Maximum impact, hero headlines |
| Section Heading | Inter | 40px (2.50rem) | 600 | 1.10 (tight) | -0.8px | Feature section titles |
| Sub-heading | Inter | 24px (1.50rem) | 500 | 1.30 (tight) | -0.24px | Card headings, sub-sections |
| Card Title | Inter | 20px (1.25rem) | 600 | 1.30 (tight) | -0.2px | Feature card titles |
| Card Title Light | Inter | 20px (1.25rem) | 500 | 1.30 (tight) | -0.2px | Secondary card headings |
| Body Large | Inter | 18px (1.13rem) | 400 | 1.50 | normal | Hero descriptions, introductions |
| Body | Inter | 16px (1.00rem) | 400 | 1.50 | normal | Standard reading text |
| Body Medium | Inter | 16px (1.00rem) | 500 | 1.50 | normal | Navigation, emphasized text |
| Button | Inter | 15px (0.94rem) | 500 | 1.50 | normal | Button labels |
| Link | Inter | 14px (0.88rem) | 500 | 1.50 | normal | Navigation links, small CTAs |
| Caption | Inter | 14px (0.88rem) | 400–500 | 1.50–1.71 | normal | Metadata, descriptions |
| Label Uppercase | Inter | 13px (0.81rem) | 500 | 1.50 | 0.65px | `text-transform: uppercase`, section labels |
| Small | Inter | 13px (0.81rem) | 400–500 | 1.50 | -0.26px | Small body text |
| Mono Code | Geist Mono | 12px (0.75rem) | 500 | 1.50 | 0.6px | `text-transform: uppercase`, technical labels |
| Mono Badge | Geist Mono | 12px (0.75rem) | 600 | 1.50 | 0.6px | `text-transform: uppercase`, status badges |
| Mono Micro | Geist Mono | 10px (0.63rem) | 500 | 1.50 | normal | `text-transform: uppercase`, tiny labels |

### Principles
- **Tight tracking at display sizes**: Inter at 40–64px uses -0.8px to -1.28px letter-spacing. This compression creates headlines that feel deliberate and space-efficient — documentation headings, not billboard copy.
- **Relaxed reading at body sizes**: 16–18px body text uses normal tracking with 150% line-height, creating generous reading lanes. Documentation demands comfort.
- **Two-font system**: Inter for all human-readable content, Geist Mono exclusively for technical/code contexts. The boundary is strict — no mixing.
- **Uppercase as hierarchy signal**: Section labels and technical tags use uppercase + positive tracking (0.6px–0.65px) as a clear visual delimiter between content types.
- **Three weights**: 400 (body/reading), 500 (UI/navigation/emphasis), 600 (headings/titles). No bold (700) in the system.

## 4. Component Stylings

### Buttons

**Primary Brand (Full-round)**
- Background: `#D94F3D` (crab red)
- Text: `#ffffff`
- Padding: 8px 24px
- Radius: 9999px (full pill)
- Font: Inter 15px weight 500
- Shadow: `rgba(0,0,0,0.06) 0px 1px 2px`
- Hover: `#C64535` (darker crab red)
- Use: Primary CTA ("Get Started", "Start Building")

**Secondary / Ghost (Full-round)**
- Background: `#ffffff`
- Text: `#2F3E46`
- Padding: 4.5px 12px
- Radius: 9999px (full pill)
- Border: `1px solid #DCE5E8`
- Font: Inter 15px weight 500
- Hover: border shifts to `#D94F3D`, text shifts to `#D94F3D`
- Use: Secondary actions ("Request Demo", "View Docs")

**Transparent / Nav Button**
- Background: transparent
- Text: `#2F3E46`
- Padding: 5px 6px
- Radius: 8px
- Border: none or `1px solid rgba(0,0,0,0.05)`
- Use: Navigation items, icon buttons

**Brand Accent Button**
- Background: `#D94F3D`
- Text: `#ffffff`
- Padding: 8px 24px
- Radius: 9999px
- Use: Special promotional CTAs

### Cards & Containers

**Standard Card**
- Background: `#ffffff`
- Border: `1px solid rgba(0,0,0,0.05)`
- Radius: 16px
- Padding: 24px
- Shadow: `rgba(0,0,0,0.03) 0px 2px 4px`
- Hover: subtle border darkening to `#DCE5E8`

**Featured Card**
- Background: `#ffffff`
- Border: `1px solid rgba(0,0,0,0.05)`
- Radius: 24px
- Padding: 32px
- Inner content areas may have their own 16px radius containers

**Logo/Trust Card**
- Background: `#F7FAFB` or `#ffffff`
- Border: `1px solid rgba(0,0,0,0.05)`
- Radius: 16px
- Centered logo/icon with consistent sizing

### Inputs & Forms

**Email Input**
- Background: transparent or `#ffffff`
- Text: `#2F3E46`
- Padding: 0px 12px (height controlled by line-height)
- Border: `1px solid #DCE5E8`
- Radius: 9999px (full pill, matching buttons)
- Focus: `1px solid var(--color-brand)` + `outline: 1px solid var(--color-brand)` (crab red)
- Placeholder: `#B0BEC5`

### Tables / Transactions

- Row: `#FFFFFF`
- Alternate Row: `#F2F7F9`
- Hover: `#E8F3F6`
- Selected: `rgba(217, 79, 61, 0.13)` (crab red tint)
- Divider: `#DCE5E8`

### Navigation
- Clean horizontal nav on `#F7FAFB`, sticky with backdrop blur
- Brand logotype left-aligned
- Links: Inter 14–15px weight 500, `#2F3E46` text
- Hover: color shifts to crab red `var(--color-brand)`
- CTA: crab red pill button right-aligned ("Get Started")
- Mobile: hamburger menu collapse at 768px

### Image Treatment
- Product screenshots with subtle 1px borders
- Rounded containers: 16px–24px radius
- Atmospheric gradient backgrounds behind hero images
- Warm red-tinted wash with soft seafoam undertones

### Status Colors (important for fintech / data-heavy contexts)

| Status | Color | Note |
|--------|-------|-------|
| Success | `#8FD4C1` | Seafoam — easier on the eyes than pure green |
| Warning | `#F6C177` | Warm amber / น้ำจิ้มซีฟู้ด tone |
| Error | `#D94F3D` | Crab red — same as brand, context differentiates |
| Info | `#5DA9E9` | Soft blue |

### Distinctive Components

**Atmospheric Hero**
- Full-width gradient wash: soft crab-red-to-white cloud-like gradient
- Centered headline with tight tracking
- Subtitle in muted `#6B7C85`
- Dual CTA buttons (crab red primary + ghost secondary)
- The gradient creates a sense of warmth and freshness

**Trust Bar / Logo Grid**
- "Loved by your favorite companies" section
- Company logos in muted grayscale
- Grid or horizontal layout with consistent sizing
- Subtle border separation between logos

**Feature Cards with Icons**
- Icon or illustration at top
- Title at 20px weight 600
- Description at 14–16px in `#6B7C85`
- Consistent padding and border treatment
- Grid layout: 2–3 columns on desktop

**CTA Footer Section**
- Dark (`#2F3E46`) or gradient background
- Large headline
- Email input with pill styling
- Crab red accent on CTAs

## 5. Layout Principles

### Spacing System
- Base unit: 8px
- Scale: 2px, 4px, 5px, 6px, 7px, 8px, 10px, 12px, 16px, 24px, 32px, 48px, 64px
- Section padding: 48px–96px vertical
- Card padding: 24px–32px
- Component gaps: 8px–16px

### Grid & Container
- Max content width: approximately 1200px
- Hero: centered single-column with generous top padding (96px+)
- Feature sections: 2–3 column CSS Grid for cards
- Full-width sections with contained content
- Consistent horizontal padding: 24px (mobile) to 32px (desktop)

### Whitespace Philosophy
- **Documentation-grade breathing room**: Every element has generous surrounding whitespace.
- **Sections as chapters**: Each feature section is a self-contained unit with 48px–96px vertical padding, creating clear "chapter breaks."
- **Content density is low**: 1–2 key messages per section with supporting imagery.

### Border Radius Scale
- Small (4px): Inline code, small tags, tooltips
- Medium (8px): Nav buttons, transparent buttons, small containers
- Standard (16px): Cards, content containers, image wrappers
- Large (24px): Featured cards, hero containers, section panels
- Full Pill (9999px): Buttons, inputs, badges, pills — the signature shape

## 6. Depth & Elevation

| Level | Treatment | Use |
|-------|-----------|-----|
| Flat (Level 0) | No shadow, no border | Page background, text blocks |
| Subtle Border (Level 1) | `1px solid rgba(0,0,0,0.05)` | Standard card borders, dividers |
| Medium Border (Level 1b) | `1px solid #DCE5E8` | Interactive elements, input borders |
| Ambient Shadow (Level 2) | `rgba(0,0,0,0.03) 0px 2px 4px` | Cards with subtle lift |
| Button Shadow (Level 2b) | `rgba(0,0,0,0.06) 0px 1px 2px` | Button micro-depth |
| Focus Ring (Accessibility) | `1px solid #D94F3D` outline | Focused inputs, active interactive elements |

**Shadow Philosophy**: The system barely uses shadows. Depth is almost entirely border-driven — ultra-subtle 5% opacity borders create separation without visual weight. When shadows appear, they're atmospheric whispers that add the barest sense of lift.

### Decorative Depth
- Hero gradient: atmospheric crab-red-to-white warm gradient behind hero content
- Background is near-white `#F7FAFB` — depth comes from card whites and border opacity variation
- No heavy color alternation between sections

## 7. Dark Mode

### Color Inversions
- **Background**: `#1A2830` (deep sea dark)
- **Text Primary**: `#EEF5F7` (near-white, ocean haze)
- **Text Secondary**: `#8FA5AE` (muted blue-gray)
- **Brand Red**: `#D94F3D` (unchanged — crab red reads well on both backgrounds)
- **Border**: `rgba(255,255,255,0.08)` (white at 8% opacity)
- **Card Background**: `#223040` (slightly lighter than page)
- **Shadow**: `rgba(0,0,0,0.4) 0px 2px 4px` (stronger shadow for contrast)

### Key Adjustments
- Buttons invert: white background dark text becomes dark surface light text
- Badge backgrounds shift to deeper tones with lighter text
- Focus ring remains crab red
- Hero gradient shifts to dark-tinted red/teal atmospheric wash

## 8. Responsive Behavior

### Breakpoints
| Name | Width | Key Changes |
|------|-------|-------------|
| Mobile | <768px | Single column, stacked layout, hamburger nav |
| Tablet | 768–1024px | Two-column grids begin, expanded padding |
| Desktop | >1024px | Full layout, 3-column grids, maximum content width |

### Touch Targets
- Buttons with full-pill shape have comfortable 8px+ vertical padding
- Navigation links spaced with adequate 16px+ gaps
- Mobile menu provides full-width tap targets

### Collapsing Strategy
- Hero: 64px → 40px headline, maintains tight tracking proportionally
- Navigation: horizontal links + CTA → hamburger menu at 768px
- Feature cards: 3-column → 2-column → single column stacked
- Section spacing: 96px → 48px on mobile
- Footer: multi-column → stacked single column
- Trust bar: grid → horizontal scroll or stacked

### Image Behavior
- Product screenshots maintain aspect ratio with responsive containers
- Hero gradient simplifies on mobile
- Full-width sections maintain edge-to-edge treatment

## 9. Agent Prompt Guide

### Quick Color Reference
- Primary CTA: Crab Red (`#D94F3D`)
- Background: Near White (`#F7FAFB`)
- Heading text: Deep Sea (`#2F3E46`)
- Body text: Blue Gray (`#6B7C85`)
- Border: `rgba(0,0,0,0.05)` (5% opacity) or `#DCE5E8`
- Brand accent: Crab Red (`#D94F3D`)
- Link hover: Crab Red (`#D94F3D`)
- Focus ring: Crab Red (`#D94F3D`)
- Success: Seafoam Green (`#8FD4C1`)
- Warning: Warm Amber (`#F6C177`)

### Example Component Prompts
- "Create a hero section on `#F7FAFB` background with atmospheric warm red-to-white gradient wash. Headline at 64px Inter weight 600, line-height 1.15, letter-spacing -1.28px, color `#2F3E46`. Subtitle at 18px Inter weight 400, line-height 1.50, color `#6B7C85`. Crab red pill CTA (`#D94F3D`, 9999px radius, 8px 24px padding) and ghost pill button (white, 1px solid `#DCE5E8`, 9999px radius)."
- "Design a card: white background, 1px solid rgba(0,0,0,0.05) border, 16px radius, 24px padding, shadow rgba(0,0,0,0.03) 0px 2px 4px. Title at 20px Inter weight 600, letter-spacing -0.2px, color `#2F3E46`. Body at 14px weight 400, `#6B7C85`."
- "Build a success pill badge: `#8FD4C1` background, `#2F3E46` text, 9999px radius, 4px 12px padding, 13px Inter weight 500, uppercase."
- "Create navigation: `#F7FAFB` sticky header with backdrop-filter blur(12px). Inter 15px weight 500 for links, `#2F3E46` text, hover to `#D94F3D`. Crab red pill CTA 'Get Started' right-aligned, 9999px radius. Bottom border: 1px solid rgba(0,0,0,0.05)."
- "Design a trust section showing company logos in muted gray. Grid layout with 16px radius containers, 1px border at 5% opacity. Label above: 'Loved by your favorite companies' at 13px Inter weight 500, uppercase, tracking 0.65px, color `#6B7C85`."

### Iteration Guide
1. Always use full-pill radius (9999px) for buttons and inputs — this is the signature shape
2. Keep borders at 5% opacity (`rgba(0,0,0,0.05)`) or `#DCE5E8` — stronger borders break the airy feeling
3. Letter-spacing scales with font size: -1.28px at 64px, -0.8px at 40px, -0.24px at 24px, normal at 16px
4. Three weights only: 400 (read), 500 (interact), 600 (announce)
5. Crab red (`#D94F3D`) is used sparingly — primary CTAs, hover states, and focus rings only; never for decorative fills
6. Geist Mono uppercase for technical labels, Inter for everything else
7. Section padding is generous: 64px–96px on desktop, 48px on mobile
8. Background is `#F7FAFB` (not pure white) — cards sit on top as true `#FFFFFF` surfaces for subtle layering
9. Success = Seafoam (`#8FD4C1`), Warning = Amber (`#F6C177`), Error = Crab Red (`#D94F3D`) — status palette maps to the seafood color story
