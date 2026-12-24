// Era Shift surface shader: vertex colours from the art crate, with
// procedural world-space PBR textures and analytical normal relief chosen by
// a material code carried in the vertex alpha (alpha = 1 - code / 64; plain
// colour has alpha 1). Patterns fade smoothly with pixel footprint so far
// views stay calm and nothing shimmers.
shader_type spatial;
render_mode cull_disabled;

varying vec3 wp;
varying vec3 wn;
varying flat float code;
varying flat float seed;
varying flat float seed_tree;
/// Height of the instance's origin: the ground a building stands on.
varying flat float base_y;
/// Whether this instance is a building (1.0) or not (0.0).
varying flat float is_bldg;
/// A building's wear (`freetown::wear_look`): 0 as built, 1 shabby, 2 run
/// down, 3 empty and boarded up, 4 spruced up.
varying flat float look;
/// 1.0 for vertices from a chunk-baked building mesh (`UV2.y >= 1.5`), 0.0 otherwise.
varying flat float baked_v;
/// A vehicle's own paint (red below 0: none), and its lamps (see
/// `Instance::lamps`): brake, left and right signals, when they blink.
varying flat vec3 paint;
varying flat float brake;
varying flat float blink_side;
varying flat float blink_at;
/// A building going up (`art::site`): the height it has got to (a great
/// one: it's done), where what's above is flattened into its working
/// deck; that deck, 0 boards or 1 concrete; and how high it is.
varying flat float site_y;
varying flat float site_deck;
/// Which side of the vehicle a point is on (+ its left, - its right).
varying float side;

/// Snow lying (0 none, 1 deep winter) and autumn colour in broadleaf trees.
uniform float snow = 0.0;
// How wet everything is after rain (0 dry to 1 soaked).
uniform float wet = 0.0;
uniform float autumn = 0.0;
/// Broadleaf trees bare (0 in leaf, 1 all bare).
uniform float bare = 0.0;
/// Time of year, months from January (0..12), for the fields.
uniform float season = 6.0;
/// The woods' trees thin out from `tree_fade.z` to `tree_fade.w` away from
/// `tree_fade.xy` (the camera's target), and the ground there takes on
/// their colour in their stead (`ground::Trees`).
uniform vec4 tree_fade = vec4(0.0, 0.0, 1e6, 2e6);
/// How wooded the ground is (ground only).
varying float woods;
/// Night: fraction of windows lit, street lamps (0..1), and their colours.
uniform float lights = 0.0;
uniform float lamps = 0.0;
/// Daylight (1 by day, about 0.1 at night): how much foam shows.
uniform float day = 1.0;
uniform vec3 window_tint = vec3(1.0, 0.8, 0.5);
uniform vec3 lamp_tint = vec3(1.0, 0.9, 0.6);
/// Moving lights (headlamps, tail lights): xyz where the light falls, w
/// its radius; and each one's colour.
uniform int pool_count = 0;
uniform vec4 pools[64];
uniform vec4 pool_tint[64];
/// The map of night light (`lamplight::glow`), one texel `glow_step`
/// apart from the map's corner: street lamps' light in red, the spill
/// of lit windows in green.
uniform sampler2D glow : filter_linear, repeat_disable, hint_default_black;
uniform float glow_step = 0.125;
/// The drawn ground's heights, one texel per lattice point `height_step`
/// apart from the map's corner, for lots draped over it.
uniform sampler2D heights : filter_nearest, repeat_disable;
uniform float height_step = 0.25;
/// World-space overlay colour map for baked static building chunks (`chunks::overlay_grid`).
uniform sampler2D overlay_map : filter_nearest, repeat_disable, hint_default_transparent;
uniform vec2 overlay_origin = vec2(0.0);
uniform vec2 overlay_size = vec2(128.0);
uniform bool overlay_on = false;

/// The drawn ground's height at a point on the map, as the terrain mesh
/// has it: two flat triangles per lattice cell, split from (i+1, j) to
/// (i, j+1).
float ground_at(vec2 p) {
	ivec2 n = textureSize(heights, 0);
	vec2 f = clamp(p / height_step, vec2(0.0), vec2(n - ivec2(1)) - 0.001);
	ivec2 i = ivec2(floor(f));
	vec2 uv = f - vec2(i);
	float a = texelFetch(heights, i, 0).r;
	float b = texelFetch(heights, i + ivec2(1, 0), 0).r;
	float d = texelFetch(heights, i + ivec2(0, 1), 0).r;
	float c = texelFetch(heights, i + ivec2(1, 1), 0).r;
	if (uv.x + uv.y <= 1.0) {
		return a + (b - a) * uv.x + (d - a) * uv.y;
	}
	return c + (d - c) * (1.0 - uv.x) + (b - c) * (1.0 - uv.y);
}

const float PLAIN = 0.0;
const float GRASS = 1.0;
const float DIRT = 2.0;
const float SAND = 3.0;
const float ROCK = 4.0;
const float SETTS = 5.0;
const float MACADAM = 6.0;
const float ASPHALT = 7.0;
const float PAVING = 8.0;
const float PLANKS = 9.0;
const float BRICK = 10.0;
const float SIDING = 11.0;
const float STONE = 12.0;
const float STUCCO = 13.0;
const float SHINGLE = 14.0;
const float SLATE = 15.0;
const float TILE = 16.0;
const float GLASS = 17.0;
const float METAL = 18.0;
const float PAINT = 19.0;
const float CONCRETE = 20.0;
const float BALLAST = 21.0;
const float TARROOF = 22.0;
const float FOLIAGE = 23.0;
const float BARK = 24.0;
const float FLOOD = 25.0;
const float LAMP = 26.0;
const float WATER = 27.0;
const float LEAVES = 28.0;
const float CROP_GRAIN = 29.0;
const float CROP_ROW = 30.0;
const float FOAM = 31.0;
const float NEON = 32.0;
const float BACKLIT = 33.0;
const float TAIL = 34.0;
const float BODY = 35.0;
const float SIGNAL = 36.0;
const float ROADMARK = 37.0;
const float CARGLASS = 38.0;
const float CURTAIN = 39.0;

void vertex() {
	paint = vec3(-1.0);
	brake = 0.0;
	blink_side = 0.0;
	blink_at = 0.0;
	side = VERTEX.x;
	woods = 0.0;
	site_y = 1e6;
	site_deck = 0.0;
	if (UV2.y >= 1.5) {
		baked_v = 1.0;
		seed = UV.x;
		base_y = UV.y;
		look = UV2.x;
		is_bldg = UV2.y > 2.5 ? 1.0 : 0.0;
		seed_tree = 0.02 + 0.96 * UV.x;
		code = floor((1.0 - COLOR.a) * 64.0 + 0.5);
		wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
		wn = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	} else {
		baked_v = 0.0;
		float reach = INSTANCE_CUSTOM.w;
		if (reach < 0.0) {
			float f = floor(-reach - 1.0 + 0.5);
			float bits = mod(f, 8.0);
			paint = INSTANCE_CUSTOM.rgb;
			brake = mod(bits, 2.0);
			float l_bit = mod(floor(bits / 2.0), 2.0);
			float r_bit = floor(bits / 4.0);
			blink_side = (l_bit > 0.5 && r_bit > 0.5) ? 2.0 : (l_bit - r_bit);
			blink_at = floor(f / 8.0) / 16.0;
			reach = 0.0;
		}
		// A train's wheels and rods (`mesh::Motion`), turned by how far it
		// has rolled (`Instance::rolled`).
		if (UV2.y > 0.2 && INSTANCE_CUSTOM.w == 0.0) {
			float r = fract(UV2.y * 4.0) * 0.25;
			float a = INSTANCE_CUSTOM.z / max(r, 0.001);
			if (UV2.y < 0.5) {
				float c = cos(a), s = sin(a);
				vec2 p = vec2(VERTEX.y - UV2.x, VERTEX.z - UV.y);
				VERTEX.y = UV2.x + p.x * c - p.y * s;
				VERTEX.z = UV.y + p.x * s + p.y * c;
				NORMAL = vec3(NORMAL.x, NORMAL.y * c - NORMAL.z * s, NORMAL.y * s + NORMAL.z * c);
			} else {
				// (The far side a quarter turn behind.)
				a += VERTEX.x < 0.0 ? 1.5707963 : 0.0;
				if (UV2.y < 0.75) {
					VERTEX.y += UV2.x * cos(a);
				}
				VERTEX.z += UV2.x * sin(a);
			}
		}
		look = 0.0;
		bool is_building = false;
		if (reach < 100.0) {
			look = floor(reach / 10.0);
			reach -= look * 10.0;
			// (See `site::cut`.)
			if (reach >= 0.9) {
				float q = reach - 1.0;
				site_deck = q >= 4.0 ? 1.0 : 0.0;
				site_y = MODEL_MATRIX[3].y + 5.0 * (q - 4.0 * site_deck);
				look = 0.0;
				reach = 0.03;
			}
			is_building = reach > 0.001;
		}
		if (reach > 0.0 && VERTEX.y < reach) {
			vec3 o = MODEL_MATRIX[3].xyz;
			vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
			bool has_heights = textureSize(heights, 0).x > 1;
			float plane_g = INSTANCE_CUSTOM.z + INSTANCE_CUSTOM.x * (w.x - o.x) + INSTANCE_CUSTOM.y * (w.z - o.z);
			float g = (reach > 1500.0 || (reach < 100.0 && has_heights)) ? ground_at(w.xz) : plane_g;
			float sy = max(length(MODEL_MATRIX[1].xyz), 1e-4);
			float shift = g - o.y;
			if (reach < 100.0) {
				if (VERTEX.y <= 0.002) {
					shift = min(shift - 0.10, -0.02);
				} else if (VERTEX.y <= 0.0095) {
					shift = shift + 0.004;
				} else {
					shift = 0.0;
				}
			}
			VERTEX.y += shift / sy;
		}
		if (site_y < 1e5) {
			float sy = max(length(MODEL_MATRIX[1].xyz), 1e-4);
			VERTEX.y = min(VERTEX.y, (site_y - MODEL_MATRIX[3].y) / sy);
			// (The garden's planted once it's done.)
			float kind = floor((1.0 - COLOR.a) * 64.0 + 0.5);
			if (kind == LEAVES || kind == FOLIAGE || kind == BARK) {
				VERTEX = vec3(0.0, -0.5, 0.0);
			}
		}
		code = floor((1.0 - COLOR.a) * 64.0 + 0.5);
		if (code == BODY) {
			code = PAINT;
			if (paint.r >= 0.0) {
				COLOR.rgb = paint;
			}
		}
		// One of the woods' far-off trees, its turn to go in x: it shrinks
		// away as the fade passes its turn.
		if (reach == 0.0 && paint.r < 0.0 && INSTANCE_CUSTOM.x > 0.0 && (code == LEAVES || code == FOLIAGE || code == BARK)) {
			float gone = (distance(MODEL_MATRIX[3].xz, tree_fade.xy) - tree_fade.z) / (tree_fade.w - tree_fade.z);
			VERTEX *= clamp((INSTANCE_CUSTOM.x - gone) * 8.0, 0.0, 1.0);
		}
		if (code == GRASS || code == ROCK) {
			woods = UV.y;
		}
		vec3 wpos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
		// Gentle breeze in tree canopies, stronger higher off the ground.
		if (code == LEAVES || code == FOLIAGE) {
			float h_rel = max(wpos.y - MODEL_MATRIX[3].y, 0.0);
			float wind = 0.012 * clamp(h_rel * 3.0, 0.0, 1.2) * (1.0 + 0.6 * wet);
			float phase = TIME * 1.65 + wpos.x * 1.9 + wpos.z * 1.3;
			float sway_x = (sin(phase) + 0.45 * sin(phase * 2.3 + wpos.y * 5.0)) * wind;
			float sway_z = (cos(phase * 0.85 + 1.1) + 0.35 * sin(phase * 1.9)) * wind * 0.7;
			wpos.x += sway_x;
			wpos.z += sway_z;
			VERTEX = (inverse(MODEL_MATRIX) * vec4(wpos, 1.0)).xyz;
		}
		wp = wpos;
		wn = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
		vec2 o = MODEL_MATRIX[3].xz;
		float inst = fract(sin(dot(floor(o * 8.0), vec2(12.9898, 78.233))) * 43758.5453);
		seed = fract(UV.x + inst);
		seed_tree = 0.02 + 0.96 * inst;
		base_y = MODEL_MATRIX[3].y;
		is_bldg = is_building ? 1.0 : 0.0;
	}
}

float hash2(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float hash3(vec3 p) {
	return hash2(p.xy + p.z * 17.17);
}

float noise2(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	float a = hash2(i), b = hash2(i + vec2(1.0, 0.0));
	float c = hash2(i + vec2(0.0, 1.0)), d = hash2(i + vec2(1.0, 1.0));
	return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Value noise + analytical gradient (value, d/dx, d/dy) for crisp bump mapping.
vec3 noise2g(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	vec2 du = 6.0 * f * (1.0 - f);
	float a = hash2(i);
	float b = hash2(i + vec2(1.0, 0.0));
	float c = hash2(i + vec2(0.0, 1.0));
	float d = hash2(i + vec2(1.0, 1.0));
	float k0 = a;
	float k1 = b - a;
	float k2 = c - a;
	float k3 = a - b - c + d;
	return vec3(
		k0 + k1 * u.x + k2 * u.y + k3 * u.x * u.y,
		du.x * (k1 + k3 * u.y),
		du.y * (k2 + k3 * u.x)
	);
}

float noise3(vec3 p) {
	vec3 i = floor(p);
	vec3 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	float n0 = mix(mix(hash3(i), hash3(i + vec3(1, 0, 0)), f.x), mix(hash3(i + vec3(0, 1, 0)), hash3(i + vec3(1, 1, 0)), f.x), f.y);
	float n1 = mix(mix(hash3(i + vec3(0, 0, 1)), hash3(i + vec3(1, 0, 1)), f.x), mix(hash3(i + vec3(0, 1, 1)), hash3(i + vec3(1, 1, 1)), f.x), f.y);
	return mix(n0, n1, f.z);
}

// Octaves rotated against each other, so no grid shows through.
float fbm2(vec2 p) {
	float s = 0.0, a = 0.5;
	mat2 r = mat2(vec2(0.8, -0.6), vec2(0.6, 0.8));
	for (int k = 0; k < 4; k++) {
		s += a * noise2(p);
		p = r * p * 2.03 + 7.1;
		a *= 0.5;
	}
	return s / 0.9375;
}

// 3-octave FBM with world-aligned gradient (val, dx, dy).
vec3 fbm2g(vec2 p) {
	float s = 0.0, a = 0.5, sc = 1.0;
	vec2 g = vec2(0.0);
	mat2 r = mat2(vec2(0.8, -0.6), vec2(0.6, 0.8));
	mat2 m = mat2(vec2(1.0, 0.0), vec2(0.0, 1.0));
	for (int k = 0; k < 3; k++) {
		vec3 n = noise2g(p);
		s += a * n.x;
		g += a * sc * (transpose(m) * n.yz);
		p = r * p * 2.03 + 7.1;
		m = r * m;
		sc *= 2.03;
		a *= 0.5;
	}
	return vec3(s / 0.875, g / 0.875);
}

// How much of a pattern with this period survives at this pixel's footprint.
// Tuned to keep medium/fine textures readable at gameplay zoom without shimmering.
float detail(float period) {
	float fw = length(fwidth(wp));
	return 1.0 - smoothstep(period * 0.35, period * 1.45, fw);
}

// Surface coordinates: across and up a wall, or over the ground for flat faces.
vec2 wall_uv() {
	if (abs(wn.y) > 0.7) {
		return wp.xz;
	}
	vec2 t = normalize(vec2(-wn.z, wn.x));
	return vec2(dot(wp.xz, t), wp.y);
}

// Orthonormal tangent basis (T along u, B along v) matching xz or wall_uv().
void surface_basis(vec3 n, out vec3 T, out vec3 B) {
	if (abs(n.y) > 0.7) {
		T = normalize(cross(n, vec3(0.0, 0.0, 1.0)));
		B = normalize(cross(T, n));
	} else {
		T = normalize(vec3(-n.z, 0.0, n.x));
		B = normalize(cross(T, n));
	}
}

// Running-bond blocks with analytical edge bevel gradient:
// returns vec4(mortar_mask 0..1, per-block random, dh/du, dh/dv).
vec4 bond_relief(vec2 uv, vec2 size, float mortar) {
	float row = floor(uv.y / size.y);
	float ux = uv.x / size.x + 0.5 * mod(row, 2.0);
	vec2 cell = vec2(floor(ux), row);
	vec2 f = vec2(fract(ux) * size.x, fract(uv.y / size.y) * size.y);
	vec2 aa = fwidth(uv) * 0.65;
	float bev = mortar * 1.9 + 0.001;
	float mx = smoothstep(0.0, mortar + aa.x, f.x) * smoothstep(0.0, mortar + aa.x, size.x - f.x);
	float my = smoothstep(0.0, mortar + aa.y, f.y) * smoothstep(0.0, mortar + aa.y, size.y - f.y);
	// Slope pushes normal outward from the recessed mortar groove into the block face.
	float gx = smoothstep(bev, mortar * 0.4, f.x) - smoothstep(bev, mortar * 0.4, size.x - f.x);
	float gy = smoothstep(bev, mortar * 0.4, f.y) - smoothstep(bev, mortar * 0.4, size.y - f.y);
	return vec4(1.0 - mx * my, hash2(cell + 3.1), gx, gy);
}

// Weather on a wall: grounded base splash/AO, subtle rain streaks from sills,
// and uneven masonry patination.
vec3 weather(vec3 c, vec2 uv, float k) {
	if (abs(wn.y) > 0.5) {
		return c;
	}
	float h = wp.y - base_y;
	float foot = smoothstep(0.11, 0.0, h) * (0.68 + 0.32 * noise2(vec2(uv.x * 26.0, h * 35.0)));
	c *= 1.0 - 0.28 * k * foot;
	float streak = smoothstep(0.52, 0.88, noise2(vec2(uv.x * 40.0, uv.y * 1.4))) * (0.55 + 0.45 * noise2(uv * vec2(8.0, 2.8)));
	c *= 1.0 - 0.14 * k * streak * detail(0.025);
	c *= 0.92 + 0.16 * fbm2(uv * vec2(1.5, 2.2) + 5.0);
	return c;
}

// Animated expanding raindrop rings in puddles: returns (gx, gy) normal tilt.
vec2 rain_ripples(vec2 p, float t) {
	vec2 g = vec2(0.0);
	for (int k = 0; k < 2; k++) {
		vec2 q = p * (k == 0 ? 11.0 : 18.0) + vec2(float(k) * 7.3, float(k) * 3.1);
		vec2 ci = floor(q);
		vec2 cf = fract(q) - 0.5;
		float h = hash2(ci + float(k) * 19.7);
		vec2 off = (vec2(hash2(ci + 1.3), hash2(ci + 4.7)) - 0.5) * 0.45;
		vec2 d = cf - off;
		float dist = length(d) + 1e-4;
		float phase = fract(t * (0.95 + 0.35 * h) + h * 6.0);
		float radius = phase * 0.44;
		float ring = exp(-pow((dist - radius) * 26.0, 2.0)) * sin((dist - radius) * 58.0);
		float fade = (1.0 - phase) * (1.0 - phase) * smoothstep(0.0, 0.08, phase);
		g += (d / dist) * ring * fade * 0.45;
	}
	return g;
}

// Stratified triplanar rock for cliffs, hills and exposed stone banks.
vec3 rock_surface(vec3 p, vec3 n, out vec2 bg, out float r_rough) {
	// Horizontal coordinate along the cliff face, vertical coordinate is height.
	vec2 horiz = abs(n.y) > 0.7 ? p.xz : vec2(dot(p.xz, normalize(vec2(-n.z, n.x))), p.y);
	vec2 strata_uv = vec2(horiz.x * 0.9, p.y * 3.8 + 0.45 * fbm2(p.xz * 0.8));
	vec3 f1 = fbm2g(strata_uv * 2.2 + 3.1);
	vec3 f2 = fbm2g(horiz * 6.5 + 11.4);
	float strata = sin(strata_uv.y * 8.5 + f1.x * 4.5);
	float ledge = smoothstep(-0.3, 0.5, strata);
	float crack = smoothstep(0.055, 0.0, abs(noise3(p * 7.5 + f1.x * 0.8) - 0.5));
	vec3 warm = vec3(0.24, 0.21, 0.17);
	vec3 cool = vec3(0.16, 0.17, 0.18);
	vec3 col = mix(cool, warm, 0.35 + 0.55 * f1.x);
	col *= 0.80 + 0.24 * ledge;
	col *= 0.84 + 0.30 * f2.x;
	col *= 1.0 - 0.42 * crack * detail(0.04);
	// Subtle moss tucked onto upward-facing rock ledges.
	float moss = smoothstep(0.30, 0.70, n.y) * smoothstep(0.42, 0.72, f2.x);
	col = mix(col, vec3(0.11, 0.19, 0.08), moss * 0.62);
	bg = (f1.yz * 0.42 + f2.yz * 0.32 + vec2(0.0, cos(strata_uv.y * 8.5 + f1.x * 4.5) * 0.22)) * detail(0.035);
	r_rough = mix(0.88, 0.96, moss);
	return col;
}

vec3 to_linear(vec3 c) {
	return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c));
}

void fragment() {
	if (code == LEAVES && bare > 0.0 && bare >= seed_tree) {
		discard;
	}
	if (code == FOAM) {
		float k = COLOR.r;
		float wash = 0.5 + 0.5 * sin(TIME * 0.9 + dot(wp.xz, vec2(1.7, 1.1)) + 3.0 * noise2(wp.xz * 0.7));
		float n = 0.65 * noise2(wp.xz * 11.0 + vec2(TIME * 0.21, -TIME * 0.15)) + 0.35 * noise2(wp.xz * 29.0 - vec2(TIME * 0.33, TIME * 0.12));
		float edge = k * k * (0.5 + 0.4 * wash) + 0.06 * k;
		if (n > edge || snow > 0.75) {
			discard;
		}
	}
	// (Past a sliver's edge what's between its corners runs over, and a
	// power of less than nothing is no number: a white glare.)
	vec3 base_srgb = clamp(COLOR.rgb, vec3(0.0), vec3(1.0));
	if (baked_v > 0.5 && overlay_on) {
		vec2 ouv = (wp.xz - overlay_origin) / max(overlay_size, vec2(1.0));
		if (ouv.x >= 0.0 && ouv.x <= 1.0 && ouv.y >= 0.0 && ouv.y <= 1.0) {
			vec4 ov = texture(overlay_map, ouv);
			if (ov.a > 0.005) {
				base_srgb = mix(base_srgb, ov.rgb, ov.a);
			}
		}
	}
	vec3 c = to_linear(base_srgb);
	if (code == FOAM) {
		c = mix(vec3(0.50, 0.62, 0.70), vec3(0.78, 0.84, 0.86), COLOR.r);
	}
	float rough = 0.9;
	float metal = 0.0;
	vec3 emit = vec3(0.0);
	vec3 backlight = vec3(0.0);
	if (code == FOAM) {
		emit = c * 0.3 * clamp(day, 0.0, 1.0);
	}
	float spec = 0.5;
	vec2 xz = wp.xz;
	// Accumulated tangent-space normal tilt (dh/du, dh/dv) and strength.
	vec2 bump_g = vec2(0.0);
	float bump_str = 0.0;
	vec3 T, B;
	surface_basis(wn, T, B);

	if (code == GRASS) {
		float patch = fbm2(xz * 0.18);
		float macro = fbm2(xz * 0.65 + 9.2);
		vec2 rx = mat2(vec2(0.82, -0.57), vec2(0.57, 0.82)) * xz;
		vec3 midg = fbm2g(rx * 2.8);
		vec3 fineg = noise2g(rx.yx * 26.0);
		float blade = noise2(vec2(xz.x * 110.0, xz.y * 32.0)) * noise2(vec2(xz.x * 32.0, xz.y * 110.0));
		// Deeper, more natural meadow palette instead of flat bright lime.
		vec3 g = c * (0.56 + 0.44 * patch) * (0.86 + 0.26 * macro);
		g = mix(g, g * vec3(1.22, 1.05, 0.54), smoothstep(0.54, 0.82, patch) * 0.65);
		g = mix(g, g * vec3(0.62, 0.90, 0.68), smoothstep(0.42, 0.14, patch) * 0.68);
		// Subtle darker damp soil showing between dense grass tufts.
		float tuft = smoothstep(0.28, 0.72, midg.x);
		g = mix(g * vec3(0.78, 0.74, 0.56), g * (0.88 + 0.24 * fineg.x), mix(0.65, tuft, detail(0.22)));
		g *= mix(1.0, 0.78 + 0.44 * fineg.x, detail(0.05));
		g *= mix(1.0, 0.80 + 0.55 * blade, detail(0.012));
		// Tiny scattered meadow wildflowers / clover flecks in sunny patches.
		vec2 fl_i = floor(xz * 22.0);
		vec2 fl_f = fract(xz * 22.0) - 0.5;
		float has_fl = step(0.955, hash2(fl_i + 14.3)) * smoothstep(0.22, 0.08, length(fl_f)) * smoothstep(0.35, 0.65, patch) * (1.0 - snow);
		vec3 fl_col = hash2(fl_i + 2.7) > 0.5 ? vec3(0.76, 0.70, 0.22) : vec3(0.78, 0.77, 0.70);
		g = mix(g, fl_col, has_fl * detail(0.025) * 0.65);

		vec2 g_bump = (midg.yz * 0.28 * detail(0.2) + fineg.yz * 0.35 * detail(0.04));
		float g_rough = mix(0.95, 0.84, tuft);

		// Triplanar layered rock breaks through on steep slopes and high ridges.
		float slope = 1.0 - wn.y;
		float crop = fbm2(xz * 0.85 + 3.3);
		float r = smoothstep(0.18, 0.38, slope + (crop - 0.5) * 0.22);
		r += smoothstep(2.4, 3.4, wp.y + (crop - 0.5) * 1.1) * smoothstep(0.45, 0.65, crop);
		float rm = clamp(r, 0.0, 0.94);
		vec2 rock_bg = vec2(0.0);
		float rock_r = 0.9;
		vec3 rock = rm > 0.01 ? rock_surface(wp, wn, rock_bg, rock_r) : vec3(0.0);
		c = mix(g, rock, rm);
		rough = mix(g_rough, rock_r, rm);
		bump_g = mix(g_bump, rock_bg, rm);
		bump_str = mix(0.32, 0.68, rm);
		spec = 0.32;
	} else if (code == DIRT) {
		vec3 n = fbm2g(xz * 2.8);
		c *= 0.80 + 0.36 * n.x;
		float damp = fbm2(xz * 0.9 + 17.0);
		c = mix(c, c * vec3(0.70, 0.66, 0.62), smoothstep(0.54, 0.80, damp) * 0.62);
		c = mix(c, c * vec3(1.14, 1.10, 1.02), smoothstep(0.45, 0.18, damp) * 0.48);
		vec2 pc = xz * 55.0;
		vec2 pi = floor(pc);
		vec2 pf = fract(pc) - 0.5 - (vec2(hash2(pi), hash2(pi + 9.7)) - 0.5) * 0.45;
		float has = step(0.68, hash2(pi + 3.3));
		float r = 0.18 + 0.16 * hash2(pi + 5.1);
		float len_p = length(pf);
		float stone = has * smoothstep(r, r * 0.55, len_p);
		float d = detail(0.018);
		c = mix(c, c * (0.78 + 0.46 * hash2(pi + 1.9)), stone * d * 0.75);
		vec3 fine = noise2g(xz * 18.0);
		c *= mix(1.0, 0.88 + 0.24 * fine.x, detail(0.055));
		bump_g = n.yz * 0.32 * detail(0.2) + fine.yz * 0.35 * detail(0.05) - pf * (stone * d * 2.2);
		bump_str = 0.48;
		rough = mix(0.95, 0.78, smoothstep(0.55, 0.80, damp));
	} else if (code == SAND) {
		float slope = 1.0 - wn.y;
		float rip_phase = dot(xz, vec2(0.8, 0.6)) * 32.0 + noise2(xz * 2.8) * 5.0;
		float rip = sin(rip_phase);
		vec3 grain = noise2g(xz * 55.0);
		vec3 sand_c = c * (0.90 + 0.16 * fbm2(xz * 3.5) + 0.05 * rip * detail(0.12));
		sand_c *= mix(1.0, 0.90 + 0.20 * grain.x, detail(0.018));
		vec2 sand_bg = vec2(0.8, 0.6) * cos(rip_phase) * 0.22 * detail(0.12) + grain.yz * 0.25 * detail(0.018);
		// Steep banks near water transition into stratified rock instead of stretched sand.
		float rm = smoothstep(0.16, 0.38, slope);
		vec2 rock_bg = vec2(0.0);
		float rock_r = 0.9;
		vec3 rock = rm > 0.01 ? rock_surface(wp, wn, rock_bg, rock_r) : vec3(0.0);
		c = mix(sand_c, rock, rm);
		bump_g = mix(sand_bg, rock_bg, rm);
		bump_str = mix(0.32, 0.65, rm);
		rough = mix(0.86, rock_r, rm);
	} else if (code == ROCK) {
		vec2 rock_bg = vec2(0.0);
		float rock_r = 0.9;
		vec3 rcol = rock_surface(wp, wn, rock_bg, rock_r);
		c = mix(c * 0.9, rcol, 0.75);
		bump_g = rock_bg;
		bump_str = 0.72;
		rough = rock_r;
	} else if (code == SETTS) {
		vec4 b = bond_relief(xz.yx, vec2(0.058, 0.038), 0.0055);
		float d = detail(0.032);
		vec3 grain = noise2g(xz * 48.0);
		// Subtle warm/cool granite & porphyry stone variety.
		vec3 tint = mix(vec3(0.92, 0.94, 0.98), vec3(1.08, 0.98, 0.90), b.y);
		c *= mix(vec3(1.0), tint * (0.82 + 0.34 * b.y), d);
		c *= mix(1.0, 0.92 + 0.16 * grain.x, detail(0.02));
		c = mix(c, c * 0.42, b.x * d);
		bump_g = (vec2(b.w, b.z) * 0.85 + grain.yz * 0.18) * d;
		bump_str = 0.58;
		rough = mix(0.62, 0.95, b.x * d);
		spec = 0.55;
	} else if (code == MACADAM) {
		vec3 base = fbm2g(xz * 3.2);
		vec3 fine = noise2g(xz * 42.0);
		c *= 0.84 + 0.28 * base.x;
		c *= mix(1.0, 0.82 + 0.36 * fine.x, detail(0.022));
		float mend = fbm2(xz * 1.8 + 31.0);
		float tar = smoothstep(0.63, 0.74, mend) * 0.65;
		c = mix(c, c * 0.68, tar);
		float cr = abs(noise2(xz * 8.0 + 2.0) - 0.5);
		float crack = smoothstep(0.014, 0.0, cr) * smoothstep(0.70, 0.80, noise2(xz * 2.1 + 8.0)) * detail(0.035);
		c *= 1.0 - 0.22 * crack;
		bump_g = base.yz * 0.22 * detail(0.25) + fine.yz * 0.42 * detail(0.022);
		bump_str = 0.44;
		rough = mix(0.84, 0.52, tar);
	} else if (code == ASPHALT) {
		// Multi-scale weathered asphalt: visible aggregate at gameplay zoom,
		// organic resurfacing variation, faint sealed cracks, NO grid boxes.
		vec3 macro = fbm2g(xz * 1.25);
		vec3 mid = fbm2g(xz * 6.5 + 4.2);
		vec3 fine = noise2g(xz * 48.0);
		c *= 0.84 + 0.24 * macro.x;
		c *= mix(1.0, 0.88 + 0.24 * mid.x, detail(0.12));
		c *= mix(1.0, 0.84 + 0.32 * fine.x, detail(0.022));
		// Fine mineral aggregate flecks (visible up close and mid-zoom).
		vec2 ac = xz * 105.0;
		vec2 ai = floor(ac);
		vec2 af = fract(ac) - 0.5 - (vec2(hash2(ai + 2.2), hash2(ai + 6.1)) - 0.5) * 0.4;
		float agg = step(0.82, hash2(ai)) * smoothstep(0.34, 0.16, length(af));
		c = mix(c, c * 1.48, agg * detail(0.012) * 0.55);
		// Organic darker bitumen resurfacing patches & subtle oil-worn sheen.
		float patch_n = fbm2(xz * 0.85 + 19.3);
		float worn = smoothstep(0.56, 0.72, patch_n);
		c = mix(c, c * 0.84, worn * 0.55);
		// Fine sealed tar cracks.
		float cr = abs(noise2(xz * 6.5 + 4.0) - 0.5);
		float crack_here = smoothstep(0.68, 0.80, noise2(xz * 2.0 + 1.7));
		float crack = smoothstep(0.014, 0.0, cr) * crack_here * detail(0.035);
		c *= 1.0 - 0.26 * crack;
		bump_g = mid.yz * 0.16 * detail(0.12) + fine.yz * 0.42 * detail(0.022);
		bump_str = 0.36;
		rough = mix(0.80, 0.56, worn) - 0.15 * crack;
		spec = 0.52;
	} else if (code == PAVING) {
		vec4 b = bond_relief(xz, vec2(0.13, 0.13), 0.0055);
		float d = detail(0.065);
		vec3 grain = noise2g(xz * 38.0);
		c *= mix(1.0, 0.90 + 0.18 * b.y, d);
		c = mix(c, c * 0.58, b.x * d);
		c *= 0.90 + 0.18 * fbm2(xz * 4.5);
		c *= mix(1.0, 0.92 + 0.16 * grain.x, detail(0.025));
		bump_g = b.zw * 0.55 * d + grain.yz * 0.22 * detail(0.025);
		bump_str = 0.42;
		rough = mix(0.82, 0.95, b.x * d);
	} else if (code == PLANKS) {
		vec2 uv = wall_uv();
		float along = abs(wn.y) > 0.7 ? xz.x : uv.y;
		float across = abs(wn.y) > 0.7 ? xz.y : uv.x;
		float p = along / 0.038;
		float id = floor(p);
		float fp = fract(p);
		float d = detail(0.028);
		float groove = smoothstep(0.0, 0.12, fp) * smoothstep(0.0, 0.08, 1.0 - fp);
		vec3 grain = noise2g(vec2(along * 8.0, across * 75.0 + id * 3.7));
		c *= mix(1.0, 0.80 + 0.34 * hash2(vec2(id, 1.7)), d);
		c *= mix(1.0, 0.58 + 0.42 * groove, d);
		c *= 0.86 + 0.28 * grain.x;
		float bevel = (smoothstep(0.18, 0.03, fp) - smoothstep(0.14, 0.02, 1.0 - fp)) * d;
		bump_g = (abs(wn.y) > 0.7 ? vec2(bevel * 0.7, grain.y * 0.25) : vec2(grain.y * 0.25, bevel * 0.7));
		bump_str = 0.48;
		rough = mix(0.88, 0.72, groove);
	} else if (code == BRICK) {
		vec2 uv = wall_uv();
		vec4 b = bond_relief(uv, vec2(0.056, 0.020), 0.0038);
		float d = detail(0.018);
		// Rich kiln-fired variation: warm reds, burnt clinkers, pale headers.
		float t = 0.84 + 0.30 * b.y;
		t *= b.y > 0.92 ? 0.64 : (b.y < 0.06 ? 1.20 : 1.0);
		vec3 clay_shift = mix(vec3(1.06, 0.95, 0.90), vec3(0.92, 0.96, 1.02), fract(b.y * 5.7));
		c *= mix(vec3(1.0), clay_shift * t, d);
		vec3 micro = noise2g(uv * 160.0);
		c *= mix(1.0, 0.88 + 0.24 * micro.x, detail(0.008));
		// Recessed lime mortar.
		c = mix(c, vec3(0.38, 0.35, 0.31) * 0.56, b.x * d * 0.82);
		c *= 0.88 + 0.24 * fbm2(uv * 2.8);
		c = weather(c, uv, 1.1);
		bump_g = b.zw * 0.82 * d + micro.yz * 0.22 * detail(0.01);
		bump_str = 0.55;
		rough = mix(0.74, 0.96, b.x * d);
	} else if (code == SIDING) {
		vec2 uv = wall_uv();
		float p = fract(uv.y / 0.024);
		float row = floor(uv.y / 0.024);
		float d = detail(0.020);
		// Clapboard overlap shadow + slight board-to-board tone variation.
		float shadow_lip = smoothstep(0.0, 0.24, p);
		c *= mix(1.0, (0.64 + 0.34 * shadow_lip + 0.06 * p) * (0.94 + 0.12 * hash2(vec2(row, 4.1))), d);
		vec3 wood = noise2g(uv * vec2(5.0, 55.0));
		c *= 0.92 + 0.14 * wood.x;
		c = weather(c, uv, 0.72);
		// Angled clapboard slope + sharp overhang lip normal.
		float lip_g = (smoothstep(0.22, 0.02, p) * 1.15 - 0.22) * d;
		bump_g = vec2(wood.y * 0.12, lip_g);
		bump_str = 0.52;
		rough = 0.68;
	} else if (code == STONE) {
		vec2 uv = wall_uv();
		vec4 b = bond_relief(uv, vec2(0.092, 0.044), 0.0048);
		float d = detail(0.036);
		vec3 mineral = fbm2g(uv * 22.0);
		vec3 tint = mix(vec3(0.93, 0.95, 0.98), vec3(1.06, 1.00, 0.92), b.y);
		c *= mix(vec3(1.0), tint * (0.78 + 0.38 * b.y), d);
		c = mix(c, c * 0.52, b.x * d);
		c *= 0.86 + 0.28 * mineral.x;
		c = weather(c, uv, 1.05);
		bump_g = b.zw * 0.85 * d + mineral.yz * 0.30 * detail(0.02);
		bump_str = 0.62;
		rough = mix(0.76, 0.96, b.x * d);
	} else if (code == STUCCO) {
		vec2 uv = wall_uv();
		vec3 plaster = fbm2g(uv * 11.0);
		vec3 fine = noise2g(uv * 48.0);
		c *= 0.88 + 0.20 * plaster.x + 0.08 * fine.x * detail(0.02);
		c *= 1.0 - 0.10 * smoothstep(0.32, 0.88, noise2(vec2(uv.x * 22.0, uv.y * 2.2)));
		c = weather(c, uv, 1.35);
		bump_g = plaster.yz * 0.30 * detail(0.08) + fine.yz * 0.32 * detail(0.02);
		bump_str = 0.42;
		rough = 0.88;
	} else if (code == SHINGLE || code == SLATE || code == TILE) {
		vec2 t2 = length(wn.xz) > 0.05 ? normalize(vec2(-wn.z, wn.x)) : vec2(1.0, 0.0);
		vec2 uv = vec2(dot(xz, t2), wp.y / max(length(wn.xz), 0.32));
		bool slate = code == SLATE;
		vec2 size = code == TILE ? vec2(0.030, 0.026) : (slate ? vec2(0.044, 0.024) : vec2(0.034, 0.019));
		vec4 b = bond_relief(uv, size, 0.0024);
		float row = fract(uv.y / size.y);
		float d = detail(size.y * 0.95);
		vec3 roof_var = slate ? mix(vec3(0.92, 0.96, 1.05), vec3(1.04, 0.98, 0.94), b.y) : vec3(1.0);
		c *= mix(vec3(1.0), roof_var * ((slate ? 0.78 : 0.74) + 0.42 * b.y), d);
		// Deep course overlap shadow lip.
		c *= mix(1.0, 0.54 + 0.46 * smoothstep(0.0, 0.32, row), d);
		float wave_g = 0.0;
		if (code == TILE) {
			float ph = (uv.x / size.x) * 6.28318;
			c *= mix(1.0, 0.72 + 0.28 * (0.5 + 0.5 * sin(ph)), d);
			wave_g = cos(ph) * 0.85 * d;
		}
		vec3 moss_n = fbm2g(uv * 2.6);
		c *= 0.84 + 0.30 * moss_n.x;
		float step_g = (smoothstep(0.28, 0.02, row) * 0.95 - 0.16) * d;
		bump_g = vec2(b.z * 0.55 * d + wave_g, step_g + b.w * 0.35 * d) + moss_n.yz * 0.14;
		bump_str = code == TILE ? 0.65 : 0.54;
		rough = slate ? mix(0.42, 0.62, b.y) : (code == TILE ? 0.72 : 0.86);
		spec = slate ? 0.65 : 0.48;
	} else if (code == GLASS) {
		vec3 v = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		float fres = pow(1.0 - min(abs(dot(v, wn)), 1.0), 2.6);
		vec2 uv = wall_uv();
		// Fake interior room behind the pane: dark depth, subtle warm/cool room tint, blinds/curtains.
		vec3 sky = mix(vec3(0.28, 0.40, 0.56), vec3(0.55, 0.66, 0.78), clamp(wn.y * 0.5 + 0.5, 0.0, 1.0)) * clamp(day, 0.12, 1.0);
		vec3 room_tint = mix(vec3(0.20, 0.22, 0.26), vec3(0.36, 0.30, 0.24), fract(seed * 5.17));
		float blind = smoothstep(0.45, 0.55, fract(seed * 3.7)) * smoothstep(0.45, 0.52, fract(uv.y / 0.12));
		vec3 inside = mix(c * 0.28 + room_tint * 0.18, room_tint * 0.55, blind * 0.45);
		float grad = 0.76 + 0.24 * fract(uv.y / 0.12);
		c = mix(inside, sky * grad, 0.28 + 0.62 * fres);
		float glint = smoothstep(0.46, 0.5, fract(uv.x * 4.0 - uv.y * 3.0)) * smoothstep(0.54, 0.5, fract(uv.x * 4.0 - uv.y * 3.0));
		c += vec3(0.11) * glint * detail(0.05) * clamp(day, 0.1, 1.0);
		rough = 0.04;
		spec = 1.0;
		metal = 0.08;
		if (lights > 0.0 && seed < lights) {
			float y = fract(uv.y / 0.12);
			float curtain = step(0.48, fract(seed * 7.31)) * smoothstep(0.15, 0.1, abs(fract(uv.x * 6.0) - 0.5) - 0.3);
			// Warm/cool slight variety between lit rooms.
			vec3 wt = mix(window_tint, window_tint * vec3(1.06, 0.90, 0.74), fract(seed * 9.13));
			float k = (0.7 + 0.5 * y) * (0.72 + 0.56 * fract(seed * 13.7)) * (1.0 - 0.5 * curtain);
			emit = wt * wt * k * 1.75;
			c = mix(c, wt * 0.32, 0.65);
		}
	} else if (code == CURTAIN) {
		vec3 v = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		float fres = pow(1.0 - min(abs(dot(v, wn)), 1.0), 2.4);
		vec2 uv = wall_uv();
		float h_rel = max(wp.y - base_y, 0.0);
		float fh = 0.15;
		float bw = 0.14;
		float fl = floor(h_rel / fh);
		float fy = fract(h_rel / fh);
		float bx = floor(uv.x / bw);
		float fx = fract(uv.x / bw);
		float d_mull = detail(0.032);
		float d_band = detail(0.06);
		bool is_spandrel = fy < 0.26;
		bool is_mullion = (fx < 0.085 || fx > 0.915);
		float frame_mask = max(is_spandrel ? d_band : 0.0, is_mullion ? d_mull : 0.0);
		// Per-room and per-floor hashes for realistic office/apartment variation.
		float floor_h = hash2(vec2(fl * 1.37, floor(seed * 97.0) + 3.1));
		float room_h = hash2(vec2(bx + floor(seed * 53.0) * 1.7, fl * 2.13));
		float pair_h = hash2(vec2(floor(bx * 0.5) + floor(seed * 41.0), fl * 1.91));
		vec3 sky = mix(vec3(0.24, 0.36, 0.54), vec3(0.56, 0.68, 0.82), clamp(wn.y * 0.5 + 0.5, 0.0, 1.0)) * clamp(day, 0.10, 1.0);
		vec3 room_tint = mix(vec3(0.14, 0.17, 0.22), vec3(0.32, 0.28, 0.22), room_h);
		float blind = smoothstep(0.42, 0.58, room_h) * smoothstep(0.45, 0.55, fy);
		vec3 glass_c = mix(c * 0.34 + room_tint * 0.20, room_tint * 0.52, blind * 0.42);
		glass_c = mix(glass_c, sky * (0.76 + 0.26 * fy), 0.26 + 0.64 * fres);
		vec3 spandrel_c = c * 0.42 + vec3(0.04, 0.045, 0.055);
		c = mix(glass_c, spandrel_c, frame_mask * 0.88);
		rough = mix(0.05, 0.36, frame_mask);
		spec = mix(1.0, 0.55, frame_mask);
		metal = mix(0.14, 0.42, frame_mask);
		// Subtle window bevel relief along spandrels and mullions.
		bump_g = vec2(is_mullion ? (fx < 0.5 ? 0.35 : -0.35) * d_mull : 0.0, is_spandrel ? 0.35 * d_band : 0.0);
		bump_str = 0.22;
		// Nighttime skyscraper illumination: clustered office suites + apartment lights, dark mechanical bands.
		bool mech_floor = (mod(fl, 16.0) == 15.0) && fl > 4.0;
		if (lights > 0.0 && !is_spandrel && !mech_floor && abs(look - 3.0) > 0.5) {
			float suite_lit = mix(room_h, pair_h, 0.58) * (0.55 + 0.65 * floor_h);
			float thresh = lights * 0.44;
			if (suite_lit < thresh) {
				vec3 cool_office = vec3(0.84, 0.92, 1.02);
				vec3 warm_room = window_tint * vec3(1.06, 0.92, 0.76);
				vec3 wt = mix(warm_room, cool_office, smoothstep(0.38, 0.68, floor_h));
				float k = (0.58 + 0.46 * fy) * (0.62 + 0.52 * room_h) * (1.0 - frame_mask * 0.92);
				emit = wt * wt * k * 1.18;
				c = mix(c, wt * 0.28, 0.50 * (1.0 - frame_mask));
			}
		}
	} else if (code == CROP_GRAIN || code == CROP_ROW) {
		vec2 cell = floor(xz);
		bool along_x = fract(sin(dot(cell, vec2(41.3, 17.9))) * 9731.0) < 0.5;
		float u = along_x ? xz.y : xz.x;
		float pitch = code == CROP_GRAIN ? 0.048 : 0.12;
		float phase = u / pitch * 6.2832;
		float row = 0.5 + 0.5 * cos(phase);
		float m = season;
		bool grain = code == CROP_GRAIN;
		vec3 soil = vec3(0.28, 0.20, 0.14);
		vec3 ploughed = mix(soil * 0.72, soil * 1.18, row);
		vec3 stubble = mix(vec3(0.58, 0.50, 0.32), vec3(0.46, 0.38, 0.24), row * 0.6);
		vec3 green = mix(vec3(0.26, 0.46, 0.16), vec3(0.38, 0.56, 0.22), noise2(xz * 3.0));
		vec3 gold = mix(vec3(0.78, 0.64, 0.28), vec3(0.88, 0.74, 0.38), noise2(xz * 4.0));
		float shoots = smoothstep(3.6, 5.2, m);
		float ripe = grain ? smoothstep(5.2, 6.3, m) : smoothstep(8.2, 9.2, m);
		float cut = grain ? smoothstep(6.8, 6.95, m) : smoothstep(9.6, 9.9, m);
		float plough = smoothstep(10.4, 10.9, m);
		vec3 col;
		if (m < 3.0) {
			col = mix(stubble, ploughed, 0.35);
		} else if (m < 3.4) {
			col = mix(mix(stubble, ploughed, 0.35), ploughed, (m - 3.0) / 0.4);
		} else if (cut > 0.0) {
			col = mix(stubble, ploughed, plough);
		} else {
			vec3 crop = mix(green, gold, ripe);
			float cover = mix(row * 0.8, 1.0, smoothstep(4.6, 6.0, m));
			col = mix(ploughed, crop, shoots * cover);
		}
		c = to_linear(col) * (0.88 + 0.24 * noise2(xz * 9.0));
		float rg = -sin(phase) * 0.55 * detail(pitch);
		bump_g = along_x ? vec2(0.0, rg) : vec2(rg, 0.0);
		bump_str = 0.45;
		rough = 0.94;
	} else if (code == WATER) {
		vec3 v = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		float fres = pow(1.0 - min(abs(dot(v, vec3(0.0, 1.0, 0.0))), 1.0), 3.0);
		vec3 rip1 = noise2g(xz * 12.0 + vec2(TIME * 0.35, -TIME * 0.22));
		vec3 rip2 = noise2g(xz * 26.0 + vec2(-TIME * 0.28, TIME * 0.31));
		c = mix(c * 0.75, vec3(0.38, 0.50, 0.62) * clamp(day, 0.15, 1.0), 0.18 + 0.62 * fres) * (0.94 + 0.10 * rip1.x);
		bump_g = (rip1.yz * 0.35 + rip2.yz * 0.22);
		bump_str = 0.32;
		rough = 0.04;
		spec = 0.85;
		float ice = smoothstep(0.75, 0.95, snow);
		if (ice > 0.0) {
			// (Blue-grey, with snow blown over it in places, and scored by
			// the skaters.)
			float blown = smoothstep(0.50, 0.72, fbm2(xz * 1.7));
			float scored = smoothstep(0.86, 0.97, noise2(vec2(xz.x * 7.0 + xz.y * 4.0, xz.y * 55.0 - xz.x * 31.0))) + smoothstep(0.88, 0.98, noise2(vec2(xz.x * 48.0 + xz.y * 30.0, xz.y * 6.0 - xz.x * 5.0)));
			vec3 sheet = mix(vec3(0.30, 0.42, 0.52), vec3(0.62, 0.70, 0.78), clamp(0.85 * blown + 0.35 * scored, 0.0, 1.0));
			c = mix(c, sheet * (0.94 + 0.10 * noise2(xz * 28.0)), ice);
			spec = mix(spec, 0.4, ice);
		}
		rough = mix(rough, 0.32, ice);
		bump_str = mix(bump_str, 0.12, ice);
	} else if (code == LAMP) {
		emit = lamp_tint * lamp_tint * lamps * 4.5;
		rough = 0.25;
	} else if (code == TAIL) {
		emit = c * (lamps * 3.2 + brake * (2.2 + 2.2 * lamps));
		rough = 0.25;
	} else if (code == SIGNAL) {
		if (blink_side > 1.5) {
			// Alternating twin crimson railroad crossing flashers (LEFT | RIGHT).
			float phase = step(0.5, fract(TIME * 1.6 + blink_at));
			float on = (side > 0.0) ? phase : (1.0 - phase);
			c = mix(c * 0.30, vec3(1.0, 0.14, 0.08), on);
			emit = vec3(1.0, 0.07, 0.03) * on * (2.6 + 2.4 * lamps);
		} else {
			float on = (blink_side * side > 0.0) ? step(0.5, fract(TIME * 1.5 + blink_at)) : 0.0;
			c = mix(c * 0.55, vec3(1.0, 0.62, 0.12), on);
			emit = vec3(1.0, 0.42, 0.04) * on * (1.5 + 1.8 * lamps);
		}
		rough = 0.25;
	} else if (code == NEON) {
		emit = c * (0.35 + 3.8 * lamps);
		rough = 0.18;
	} else if (code == BACKLIT) {
		emit = c * lamp_tint * lamps * 1.0;
	} else if (code == METAL) {
		vec3 pat = fbm2g(vec2(xz.x + xz.y, wp.y) * 18.0);
		c *= 0.86 + 0.22 * pat.x;
		bump_g = pat.yz * 0.14 * detail(0.04);
		bump_str = 0.22;
		rough = mix(0.28, 0.48, pat.x);
		metal = 0.72;
		spec = 0.75;
	} else if (code == PAINT) {
		rough = 0.22;
		spec = 0.78;
		CLEARCOAT = 0.85;
		CLEARCOAT_ROUGHNESS = 0.10;
	} else if (code == CARGLASS) {
		vec3 v = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		float fres = pow(1.0 - clamp(abs(dot(v, normalize(wn))), 0.0, 1.0), 3.0);
		vec3 sky = mix(vec3(0.18, 0.28, 0.44), vec3(0.56, 0.70, 0.86), clamp(wn.y * 0.55 + 0.45, 0.0, 1.0)) * clamp(day, 0.12, 1.0);
		vec3 cabin = c * 0.20;
		c = mix(cabin, sky, 0.10 + 0.62 * fres);
		rough = 0.03;
		spec = 1.0;
		metal = 0.16;
		CLEARCOAT = 1.0;
		CLEARCOAT_ROUGHNESS = 0.03;
	} else if (code == ROADMARK) {
		// Matte traffic paint with subtle asphalt aggregate & tyre wear showing through.
		float wear = smoothstep(0.45, 0.82, fbm2(xz * 12.0 + 3.1));
		float chip = step(0.76, noise2(xz * 58.0)) * detail(0.018);
		vec3 asph = vec3(0.07, 0.07, 0.08);
		c = mix(c * (0.86 + 0.12 * noise2(xz * 24.0)), asph, 0.22 * wear + 0.28 * chip);
		bump_g = noise2g(xz * 45.0).yz * 0.22 * detail(0.02);
		bump_str = 0.25;
		rough = mix(0.76, 0.88, wear);
		spec = 0.42;
	} else if (code == CONCRETE) {
		vec2 uv = wall_uv();
		vec3 macro = fbm2g(uv * 3.5);
		vec3 fine = noise2g(uv * 38.0);
		c *= 0.86 + 0.22 * macro.x + 0.08 * fine.x * detail(0.02);
		// Poured concrete panel seams & horizontal formwork joints with relief.
		vec4 pan = bond_relief(uv, vec2(0.28, 0.18), 0.004);
		float dp = detail(0.09);
		c *= 1.0 - 0.18 * pan.x * dp;
		c *= mix(1.0, 0.94 + 0.12 * pan.y, dp);
		// Tie-rod dimples near panel centres.
		vec2 tc = fract(uv / vec2(0.14, 0.18)) - 0.5;
		float tie = smoothstep(0.075, 0.03, length(tc)) * detail(0.03);
		c *= 1.0 - 0.20 * tie;
		c = weather(c, uv, 1.35);
		bump_g = pan.zw * 0.45 * dp + macro.yz * 0.16 * detail(0.15) + fine.yz * 0.26 * detail(0.02);
		bump_str = 0.44;
		rough = mix(0.78, 0.94, macro.x);
	} else if (code == BALLAST) {
		vec3 fine = noise2g(xz * 55.0);
		c *= mix(1.0, 0.68 + 0.64 * fine.x, detail(0.018));
		c *= 0.88 + 0.24 * noise2(xz * 6.0);
		bump_g = fine.yz * 0.55 * detail(0.018);
		bump_str = 0.55;
		rough = 0.94;
	} else if (code == TARROOF) {
		// Rolled bitumen strips + gravel ballast + weathered roof pools.
		vec3 macro = fbm2g(xz * 3.5);
		vec3 gravel = noise2g(xz * 52.0);
		float strip = fract(xz.x / 0.18);
		float seam_d = detail(0.08);
		float seam = smoothstep(0.04, 0.0, strip) + smoothstep(0.96, 1.0, strip);
		c *= 0.84 + 0.28 * macro.x;
		c *= mix(1.0, 0.82 + 0.34 * gravel.x, detail(0.018));
		c *= 1.0 - 0.18 * seam * seam_d;
		float seam_g = (smoothstep(0.08, 0.01, strip) - smoothstep(0.92, 0.99, strip)) * seam_d * 0.55;
		bump_g = vec2(seam_g, 0.0) + gravel.yz * 0.35 * detail(0.018) + macro.yz * 0.14;
		bump_str = 0.42;
		rough = mix(0.84, 0.62, smoothstep(0.55, 0.78, macro.x));
	} else if (code == FOLIAGE || code == LEAVES) {
		// Leaf-cluster shading & normal breakup so canopies feel leafy, not faceted.
		float n = noise3(wp * 24.0);
		float m = noise3(wp * 8.0);
		vec3 lg = fbm2g(vec2(wp.x * 16.0 + wp.y * 9.0, wp.z * 16.0 - wp.y * 7.0));
		c *= mix(1.0, 0.66 + 0.58 * n, detail(0.035)) * (0.82 + 0.34 * m);
		// Sunlit top crowns, cooler shadowed undersides.
		float crown = clamp(wn.y * 0.5 + 0.5, 0.0, 1.0);
		c *= mix(vec3(0.70, 0.76, 0.80), vec3(1.16, 1.14, 0.98), crown);
		bump_g = lg.yz * 0.68 * detail(0.04);
		bump_str = 0.62;
		rough = 0.84;
		spec = 0.35;
		// Subsurface backlit glow when sunlight filters through leaves.
		backlight = c * 0.42 * clamp(day, 0.0, 1.0);
	} else if (code == FLOOD) {
		vec3 v = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		float fres = pow(1.0 - min(abs(dot(v, vec3(0.0, 1.0, 0.0))), 1.0), 3.0);
		float swirl = fbm2(xz * 1.3 + vec2(TIME * 0.05, TIME * 0.03));
		vec3 rip = noise2g(xz * 9.0 + vec2(TIME * 0.4, -TIME * 0.3));
		vec3 mud = c * (0.78 + 0.42 * swirl);
		vec3 sky = vec3(0.30, 0.36, 0.42) * clamp(day, 0.15, 1.0);
		c = mix(mud * 0.95, sky * 0.55, 0.08 + 0.25 * fres) * (0.92 + 0.14 * rip.x);
		bump_g = rip.yz * 0.35;
		bump_str = 0.28;
		rough = 0.16;
		spec = 0.45;
	} else if (code == BARK) {
		vec2 t2 = normalize(vec2(-wn.z, wn.x) + 1e-4);
		vec2 buv = vec2(dot(xz, t2) * 95.0, wp.y * 12.0);
		vec3 bng = noise2g(buv);
		c *= 0.74 + 0.46 * bng.x;
		bump_g = vec2(bng.y * 0.85, bng.z * 0.25) * detail(0.02);
		bump_str = 0.65;
		rough = 0.94;
	}

	// Hillside retaining foundations: any wall skirt stretched below `base_y`
	// turns into coursed stone masonry with a crisp water-table coping ledge.
	float below_base = is_bldg > 0.5 ? (base_y - wp.y) : 0.0;
	if (below_base > 0.014 && abs(wn.y) < 0.5 && code != BARK && code != LEAVES && code != FOLIAGE) {
		vec2 fuv = wall_uv();
		vec4 fb = bond_relief(fuv, vec2(0.095, 0.046), 0.005);
		float fd = detail(0.036);
		vec3 fmin = fbm2g(fuv * 18.0);
		vec3 stone_c = vec3(0.28, 0.27, 0.25) * mix(1.0, 0.80 + 0.36 * fb.y, fd);
		stone_c = mix(stone_c, stone_c * 0.50, fb.x * fd);
		stone_c *= 0.86 + 0.24 * fmin.x;
		// Dark damp band near ground + crisp cap shadow just under the water-table.
		float cap_band = smoothstep(0.014, 0.024, below_base) * (1.0 - smoothstep(0.032, 0.046, below_base));
		stone_c *= 1.0 - 0.34 * cap_band;
		c = mix(c, stone_c, smoothstep(0.014, 0.028, below_base));
		bump_g = mix(bump_g, fb.zw * 0.80 * fd + fmin.yz * 0.28 * detail(0.02), smoothstep(0.014, 0.028, below_base));
		bump_str = mix(bump_str, 0.58, smoothstep(0.014, 0.028, below_base));
		rough = mix(rough, 0.86, smoothstep(0.014, 0.028, below_base));
	}

	// Wear and renovation: grime, flaking paint, patched roofs, long grass
	// and boarded windows on run-down buildings; fresh paint and washed
	// glass on spruced-up ones.
	if (look > 0.5 && code != LEAVES && code != FOLIAGE && code != BARK && code != NEON && code != BACKLIT && code != LAMP) {
		vec2 uv = wall_uv();
		float lum = dot(c, vec3(0.3, 0.59, 0.11));
		if (look < 3.5) {
			float g = look / 3.0;
			float rot = clamp(look - 1.0, 0.0, 2.0) / 2.0;
			c = mix(c, vec3(lum), 0.3 * g);
			if (look > 2.5) {
				// Abandoned: weathered grey and dark, to read at a glance
				// (Kyle: "it's not obvious when buildings are abandoned").
				c = mix(c, vec3(lum) * vec3(0.9, 0.88, 0.84), 0.5) * 0.72;
			}
			if (abs(wn.y) < 0.5) {
				float h = wp.y - base_y;
				float streak = smoothstep(0.45, 0.85, noise2(vec2(uv.x * 38.0, uv.y * 2.0)));
				c *= 1.0 - g * (0.22 * streak * detail(0.03) + 0.18 * smoothstep(0.08, 0.0, h));
				if (code == SIDING || code == PAINT || code == STUCCO || code == PLAIN || code == PLANKS) {
					float t = 0.7 - 0.08 * g;
					float flake = smoothstep(t, t + 0.05, fbm2(uv * vec2(36.0, 44.0) + seed_tree * 9.0));
					vec3 worn = mix(vec3(lum), vec3(0.42, 0.38, 0.32), 0.5) * 0.8;
					c = mix(c, worn, 0.7 * flake * rot * detail(0.012));
				}
			} else if (code == SHINGLE || code == SLATE || code == TILE || code == TARROOF) {
				float patchy = smoothstep(0.62, 0.8, noise2(xz * 48.0 + seed_tree * 5.0)) * detail(0.02);
				c = mix(c, c * vec3(0.72, 0.8, 0.62), patchy * 0.8 * rot);
			} else if (code == GRASS) {
				float n = fbm2(xz * 9.0);
				c = mix(c, mix(vec3(0.40, 0.36, 0.18), vec3(0.30, 0.24, 0.16), n), (look > 2.5 ? 0.8 : 0.55) * g);
				if (look > 2.5) {
					// Grown over: clumps of weeds in the dead grass.
					float tuft = smoothstep(0.52, 0.68, noise2(xz * 55.0)) * detail(0.02);
					c = mix(c, vec3(0.15, 0.21, 0.07), 0.65 * tuft);
				}
			}
			if (code == GLASS) {
				float boarded = look > 2.5 ? 1.0 : (look > 1.5 ? 0.2 : 0.0);
				if (seed < boarded) {
					float plank = fract(uv.y / 0.018);
					c = vec3(0.30, 0.24, 0.17) * (0.85 + 0.15 * noise2(vec2(uv.x * 30.0, floor(uv.y / 0.018))));
					c *= mix(1.0, 0.7, smoothstep(0.85, 1.0, plank) * detail(0.018));
					rough = 0.95;
					spec = 0.1;
					emit = vec3(0.0);
				} else {
					c *= 0.75;
					if (look > 2.5) {
						emit = vec3(0.0);
					}
				}
			}
		} else {
			c = mix(vec3(lum), c, 1.18) * 1.06;
			if (code == GLASS) {
				rough = 0.03;
			} else if (code == GRASS) {
				c = mix(c, vec3(0.14, 0.34, 0.09), 0.2);
			}
		}
	}

	// Autumn: broadleaf crowns turn to maples, oaks, and birches.
	if (autumn > 0.0 && code == LEAVES) {
		float t = seed_tree;
		float k = clamp(autumn * (0.55 + 0.9 * fract(t * 7.13)), 0.0, 1.0);
		vec3 fall = t < 0.3 ? vec3(0.62, 0.13, 0.05) : (t < 0.62 ? vec3(0.82, 0.38, 0.06) : vec3(0.86, 0.66, 0.12));
		fall *= 0.8 + 0.4 * noise3(wp * 18.0);
		c = mix(c, fall, k * (0.75 + 0.25 * noise3(wp * 9.0)));
		backlight = c * 0.45 * clamp(day, 0.0, 1.0);
	}

	// Woods too far off to draw their trees: the ground in their colour,
	// broken up as their crowns are.
	float canopy = 0.0;
	if (woods > 0.02) {
		canopy = smoothstep(tree_fade.z, tree_fade.w, distance(wp.xz, tree_fade.xy)) * smoothstep(0.03, 0.55, woods);
		if (canopy > 0.0) {
			float clump = noise2(xz * 0.9) * 0.6 + noise2(xz * 0.31 + 4.0) * 0.4;
			vec3 crowns = to_linear(vec3(0.23, 0.42, 0.21)) * (0.72 + 0.5 * clump);
			crowns = mix(crowns, vec3(0.60, 0.33, 0.09), autumn * 0.45);
			crowns = mix(crowns, vec3(0.16, 0.13, 0.10), bare * 0.5);
			c = mix(c, crowns, canopy * 0.88);
			bump_str *= 1.0 - canopy;
		}
	}

	// Snow on sky-facing surfaces; calmer albedo so highlights don't clip,
	// and softer organic road slush instead of speckled dots.
	if (snow > 0.0 && wn.y > 0.35 && code != GLASS && code != CURTAIN && code != FLOOD && code != WATER && code != PAINT && code != METAL) {
		float cover = snow * smoothstep(0.35, 0.8, wn.y);
		bool street = code == SETTS || code == ASPHALT || code == MACADAM || code == PAVING || code == DIRT || code == BALLAST;
		if (street) {
			float slush_n = fbm2(xz * 2.2 + 5.3);
			cover *= 0.38 * smoothstep(0.32, 0.72, slush_n);
		}
		float drift = fbm2(xz * 1.3 + 11.0);
		cover *= smoothstep(0.0, 0.35, snow + drift * 0.6 - 0.3);
		if (code == FOLIAGE || code == LEAVES) {
			cover *= 0.72 * smoothstep(0.32, 0.7, noise3(wp * 22.0));
		}
		cover *= 1.0 - 0.62 * canopy;
		vec3 snow_g = fbm2g(xz * 5.0);
		vec3 white = vec3(0.72, 0.77, 0.84) * (0.94 + 0.10 * snow_g.x);
		float cov = clamp(cover, 0.0, 1.0);
		c = mix(c, street ? vec3(0.46, 0.48, 0.52) : white, cov);
		rough = mix(rough, street ? 0.42 : 0.68, cov);
		bump_g = mix(bump_g, snow_g.yz * 0.25, cov * 0.7);
		bump_str = mix(bump_str, 0.25, cov);
		backlight *= (1.0 - cov * 0.7);
	}

	// Wet after rain: darker, glossier surfaces + mirror puddles with animated raindrop ripples.
	if (wet > 0.0 && code != WATER && code != FLOOD && code != GLASS && code != LAMP && code != NEON) {
		bool street = code == SETTS || code == ASPHALT || code == MACADAM || code == PAVING || code == DIRT || code == BALLAST || code == CONCRETE;
		bool roof = code == SHINGLE || code == SLATE || code == TILE || code == TARROOF || code == METAL;
		bool green = code == GRASS || code == FOLIAGE || code == LEAVES || code == CROP_GRAIN || code == CROP_ROW;
		float k = wet * (street ? 1.0 : (roof ? 0.85 : (green ? 0.32 : 0.48))) * (1.0 - snow);
		c *= 1.0 - 0.40 * k;
		rough = mix(rough, street ? 0.16 : 0.34, k);
		spec = mix(spec, 0.72, k);
		if (street && wn.y > 0.85) {
			float puddle = smoothstep(0.54, 0.65, fbm2(xz * 2.8 + 3.7)) * k;
			c = mix(c, c * 0.56, puddle);
			rough = mix(rough, 0.025, puddle);
			spec = mix(spec, 0.95, puddle);
			vec2 rip = rain_ripples(xz, TIME) * puddle * detail(0.03);
			bump_g = mix(bump_g, rip, puddle);
			bump_str = mix(bump_str, 0.35, puddle);
		}
	}

	// Apply analytical tangent-space normal relief.
	vec3 n_world = wn;
	if (bump_str > 0.001) {
		vec2 bg = clamp(bump_g * bump_str, vec2(-0.85), vec2(0.85));
		n_world = normalize(wn - T * bg.x - B * bg.y);
		NORMAL = normalize((VIEW_MATRIX * vec4(n_world, 0.0)).xyz);
	}

	// Going up: no lights on in it, its yard trodden to mud, and a deck of
	// earth, then of boards or concrete, where it has got to.
	if (site_y < 1e5) {
		emit = vec3(0.0);
		bool deck = wp.y > site_y - 0.0025;
		if (deck || code == GRASS || code == FOLIAGE || code == LEAVES) {
			vec3 lump = noise2g(xz * 42.0);
			float blot = fbm2(xz * 7.0);
			bool earth = !deck || site_y - base_y < 0.05;
			vec3 floor_c;
			if (earth) {
				floor_c = vec3(0.150, 0.098, 0.058) * (0.70 + 0.45 * blot + 0.30 * lump.x);
			} else if (site_deck > 0.5) {
				floor_c = vec3(0.34, 0.33, 0.31) * (0.86 + 0.22 * blot);
			} else {
				float board = fract(xz.x / 0.03);
				float own = hash2(vec2(floor(xz.x / 0.03), 3.0));
				floor_c = vec3(0.46, 0.32, 0.18) * (0.78 + 0.34 * own) * mix(1.0, 0.72, smoothstep(0.84, 1.0, board) * detail(0.03));
			}
			c = mix(floor_c, vec3(0.72, 0.77, 0.84), 0.55 * snow) * (1.0 - 0.35 * wet);
			rough = mix(0.95, 0.45, wet);
			metal = 0.0;
			n_world = earth ? normalize(vec3(-lump.y, 9.0, -lump.z)) : vec3(0.0, 1.0, 0.0);
			NORMAL = normalize((VIEW_MATRIX * vec4(n_world, 0.0)).xyz);
		}
	}

	// (A wall flattened to nothing can still catch a pixel, with no sense
	// in where it is: that would glare white.)
	if (site_y < 1e5 && (any(isnan(wp + c + NORMAL)) || any(isinf(wp + c + NORMAL)) || isnan(rough + spec + metal))) {
		discard;
	}

	ALBEDO = c;
	ROUGHNESS = clamp(rough, 0.02, 1.0);
	METALLIC = metal;
	SPECULAR = spec;
	if (length(backlight) > 0.001) {
		BACKLIGHT = backlight;
	}

	// Street lamps and lit windows from the light map.
	if (lamps > 0.0 || lights > 0.0) {
		vec2 span = vec2(textureSize(glow, 0)) * glow_step;
		vec2 gl = texture(glow, (wp.xz + wn.xz * 0.12) / span).rg;
		if (gl.r + gl.g > 0.002) {
			float up = textureSize(heights, 0).x > 1 ? wp.y - ground_at(wp.xz) : 0.0;
			float face = 0.55 + 0.45 * max(n_world.y, 0.0);
			float lamp_k = gl.r * (1.0 - smoothstep(0.2, 0.55, up)) * face * lamps;
			float win_k = gl.g * (1.0 - smoothstep(0.04, 0.3, up)) * face * lights;
			emit += ALBEDO * (lamp_tint * lamp_k * 0.85 + window_tint * window_tint * win_k * 3.0);
		}
	}
	// Moving lights (headlamps, tail lamps).
	if (lamps > 0.0 && pool_count > 0) {
		vec3 lit = vec3(0.0);
		for (int i = 0; i < pool_count; i++) {
			vec3 d = pools[i].xyz - wp;
			float r = pools[i].w;
			float flat_d2 = dot(d.xz, d.xz);
			if (flat_d2 > 9.0 * r * r) {
				continue;
			}
			float fall = exp(-flat_d2 / (r * r)) * smoothstep(-0.2, 0.0, d.y);
			float facing = clamp(dot(n_world, normalize(d)) * 0.7 + 0.3, 0.0, 1.0);
			lit += pool_tint[i].rgb * (fall * facing);
		}
		emit += ALBEDO * min(lit, vec3(1.6)) * lamps * 1.4;
	}
	EMISSION = emit;
}
