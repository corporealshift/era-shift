// Era Shift surface shader: vertex colours from the art crate, with a
// procedural, world-space texture chosen by a material code carried in the
// vertex alpha (alpha = 1 - code / 64; plain colour has alpha 1). Patterns
// fade out with distance, so far views stay calm and nothing shimmers.
shader_type spatial;
render_mode cull_disabled;

varying vec3 wp;
varying vec3 wn;
varying flat float code;
varying flat float seed;
varying flat float seed_tree;
/// Height of the instance's origin: the ground a building stands on.
varying flat float base_y;
/// A building's wear (`freetown::wear_look`): 0 as built, 1 shabby, 2 run
/// down, 3 empty and boarded up, 4 spruced up.
varying flat float look;
/// A vehicle's own paint (red below 0: none), and its lamps (see
/// `Instance::lamps`): brake, left and right signals, when they blink.
varying flat vec3 paint;
varying flat float brake;
varying flat float blink_side;
varying flat float blink_at;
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

void vertex() {
	// Standing on the ground (INSTANCE_CUSTOM: the ground's rise along x
	// and z, its height at the origin, and how high above the base a
	// point follows it; 0 for none). A building's foot is carried down
	// the slope to the ground where it falls away, a little under it so
	// no seam shows; a lawn or lot (a big reach) lies on the ground whole.
	// A paved lot (reach past 1500) is draped over the ground itself, each
	// point at the ground's height under it, so no slope or hump buries it.
	float reach = INSTANCE_CUSTOM.w;
	// A vehicle carries its paint and lamps instead (a negative reach).
	paint = vec3(-1.0);
	brake = 0.0;
	blink_side = 0.0;
	blink_at = 0.0;
	side = VERTEX.x;
	if (reach < 0.0) {
		float f = floor(-reach - 1.0 + 0.5);
		float bits = mod(f, 8.0);
		paint = INSTANCE_CUSTOM.rgb;
		brake = mod(bits, 2.0);
		blink_side = mod(floor(bits / 2.0), 2.0) - floor(bits / 4.0);
		blink_at = floor(f / 8.0) / 16.0;
		reach = 0.0;
	}
	// A building's reach carries its wear look in steps of 10.
	look = 0.0;
	if (reach < 100.0) {
		look = floor(reach / 10.0);
		reach -= look * 10.0;
	}
	if (reach > 0.0 && VERTEX.y < reach) {
		vec3 o = MODEL_MATRIX[3].xyz;
		vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
		float g = reach > 1500.0 ? ground_at(w.xz) : INSTANCE_CUSTOM.z + INSTANCE_CUSTOM.x * (w.x - o.x) + INSTANCE_CUSTOM.y * (w.z - o.z);
		float sy = max(length(MODEL_MATRIX[1].xyz), 1e-4);
		float shift = g - o.y;
		if (reach < 100.0) {
			shift = min(shift - (VERTEX.y <= 0.001 ? 0.03 : 0.0), 0.0);
		}
		VERTEX.y += shift / sy;
	}
	wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	wn = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	code = floor((1.0 - COLOR.a) * 64.0 + 0.5);
	if (code == BODY) {
		code = PAINT;
		if (paint.r >= 0.0) {
			COLOR.rgb = paint;
		}
	}
	// Per-pane seed from the mesh, mixed with where this instance stands.
	vec2 o = MODEL_MATRIX[3].xz;
	float inst = fract(sin(dot(floor(o * 8.0), vec2(12.9898, 78.233))) * 43758.5453);
	seed = fract(UV.x + inst);
	seed_tree = 0.02 + 0.96 * inst;
	base_y = MODEL_MATRIX[3].y;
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

// How much of a pattern with this period survives at this pixel's footprint.
float detail(float period) {
	float fw = length(fwidth(wp));
	return 1.0 - smoothstep(period * 0.25, period * 0.9, fw);
}

// Surface coordinates: across and up a wall, or over the ground for flat faces.
vec2 wall_uv() {
	if (abs(wn.y) > 0.7) {
		return wp.xz;
	}
	vec2 t = normalize(vec2(-wn.z, wn.x));
	return vec2(dot(wp.xz, t), wp.y);
}

// Running-bond blocks: returns (mortar mask 0..1, per-block random).
vec2 bond(vec2 uv, vec2 size, float mortar) {
	float row = floor(uv.y / size.y);
	float ux = uv.x / size.x + 0.5 * mod(row, 2.0);
	vec2 cell = vec2(floor(ux), row);
	vec2 f = vec2(fract(ux) * size.x, fract(uv.y / size.y) * size.y);
	vec2 aa = fwidth(uv) * 0.75;
	float mx = smoothstep(0.0, mortar + aa.x, f.x) * smoothstep(0.0, mortar + aa.x, size.x - f.x);
	float my = smoothstep(0.0, mortar + aa.y, f.y) * smoothstep(0.0, mortar + aa.y, size.y - f.y);
	return vec2(1.0 - mx * my, hash2(cell + 3.1));
}

// Weather on a wall: a dirty band where it meets the ground (splash and
// damp), faint rain streaks run down from ledges and sills, and soot
// gathering under the eaves of old walls. `k` scales it (stucco and
// concrete show it most).
vec3 weather(vec3 c, vec2 uv, float k) {
	if (abs(wn.y) > 0.5) {
		return c;
	}
	float h = wp.y - base_y;
	float foot = smoothstep(0.07, 0.0, h) * (0.65 + 0.35 * noise2(vec2(uv.x * 30.0, h * 40.0)));
	c *= 1.0 - 0.22 * k * foot;
	float streak = smoothstep(0.55, 0.9, noise2(vec2(uv.x * 45.0, uv.y * 1.3))) * (0.6 + 0.4 * noise2(uv * vec2(9.0, 3.0)));
	c *= 1.0 - 0.12 * k * streak * detail(0.03);
	// Broad patches where the wall has weathered unevenly.
	c *= 0.94 + 0.12 * fbm2(uv * vec2(1.6, 2.4) + 5.0);
	return c;
}

vec3 to_linear(vec3 c) {
	return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c));
}

void fragment() {
	// Bare in winter: each tree (its instance position) drops its leaves at
	// its own time; the limbs stay.
	if (code == LEAVES && bare > 0.0 && bare >= seed_tree) {
		discard;
	}
	// Surf along the shore: thick at the bank, breaking up into drifting
	// flecks further out, washing in and out; none on winter ice.
	if (code == FOAM) {
		float k = COLOR.r;
		float wash = 0.5 + 0.5 * sin(TIME * 0.9 + dot(wp.xz, vec2(1.7, 1.1)) + 3.0 * noise2(wp.xz * 0.7));
		float n = 0.65 * noise2(wp.xz * 11.0 + vec2(TIME * 0.21, -TIME * 0.15)) + 0.35 * noise2(wp.xz * 29.0 - vec2(TIME * 0.33, TIME * 0.12));
		float edge = k * k * (0.5 + 0.4 * wash) + 0.06 * k;
		if (n > edge || snow > 0.75) {
			discard;
		}
	}
	vec3 c = to_linear(COLOR.rgb);
	if (code == FOAM) {
		c = mix(vec3(0.50, 0.62, 0.70), vec3(0.78, 0.84, 0.86), COLOR.r);
	}
	float rough = 0.9;
	float metal = 0.0;
	vec3 emit = vec3(0.0);
	if (code == FOAM) {
		// Churned water scatters light: pale even in a bank's shadow.
		emit = c * 0.3 * clamp(day, 0.0, 1.0);
	}
	float spec = 0.5;
	vec2 xz = wp.xz;
	if (code == GRASS) {
		float patch = fbm2(xz * 0.22);
		vec2 rx = mat2(vec2(0.82, -0.57), vec2(0.57, 0.82)) * xz;
		float mid = noise2(rx * 3.1);
		float fine = noise2(rx.yx * 31.0);
		float blade = noise2(vec2(xz.x * 140.0, xz.y * 40.0)) * noise2(vec2(xz.x * 40.0, xz.y * 140.0));
		vec3 g = c * (0.7 + 0.55 * patch);
		// Dry, yellower meadow in patches, lush dark green in hollows,
		// clumps, and blades up close.
		g = mix(g, g * vec3(1.3, 1.12, 0.55), smoothstep(0.5, 0.8, patch) * 0.75);
		g = mix(g, g * vec3(0.7, 0.95, 0.75), smoothstep(0.4, 0.15, patch) * 0.6);
		g *= mix(1.0, 0.72 + 0.5 * mid, detail(0.4));
		g *= mix(1.0, 0.75 + 0.5 * fine, detail(0.04));
		g *= mix(1.0, 0.8 + 0.6 * blade, detail(0.008));
		// Bare rock on steep ground and toward the hilltops.
		// Bare rock breaks through on steep ground and the highest tops, in
		// scattered outcrops rather than a solid cap.
		float slope = 1.0 - wn.y;
		float crop = fbm2(xz * 0.9 + 3.3);
		float r = smoothstep(0.25, 0.45, slope + (crop - 0.5) * 0.3);
		r += smoothstep(2.4, 3.4, wp.y + (crop - 0.5) * 1.2) * smoothstep(0.45, 0.65, crop);
		vec3 rock = vec3(0.30, 0.27, 0.22) * (0.65 + 0.7 * fbm2(xz * 3.0 + wp.y));
		rock *= 1.0 - 0.3 * smoothstep(0.03, 0.0, abs(noise2(xz * 7.0) - 0.5)) * detail(0.05);
		c = mix(g, rock, clamp(r, 0.0, 0.8));
	} else if (code == DIRT) {
		float n = fbm2(xz * 2.5);
		c *= 0.84 + 0.3 * n;
		// Darker damp ground in hollows, paler dry dust on the crown.
		float damp = fbm2(xz * 0.9 + 17.0);
		c = mix(c, c * vec3(0.72, 0.7, 0.68), smoothstep(0.55, 0.8, damp) * 0.6);
		c = mix(c, c * vec3(1.12, 1.1, 1.04), smoothstep(0.45, 0.2, damp) * 0.5);
		// Scattered small stones: a few per cell, each a round speck with a
		// lit top and a shadowed foot.
		vec2 pc = xz * 70.0;
		vec2 pi = floor(pc);
		vec2 pf = fract(pc) - 0.5 - (vec2(hash2(pi), hash2(pi + 9.7)) - 0.5) * 0.5;
		float has = step(0.72, hash2(pi + 3.3));
		float r = 0.16 + 0.14 * hash2(pi + 5.1);
		float stone = has * smoothstep(r, r * 0.6, length(pf));
		float d = detail(0.014);
		c = mix(c, c * (0.8 + 0.4 * hash2(pi + 1.9)) * (1.0 + 0.25 * clamp(-pf.y / r, 0.0, 1.0)), stone * d * 0.7);
		c *= mix(1.0, 0.9 + 0.2 * noise2(xz * 14.0), detail(0.07));
	} else if (code == SAND) {
		float rip = sin(dot(xz, vec2(0.8, 0.6)) * 38.0 + noise2(xz * 3.0) * 6.0);
		c *= 0.94 + 0.1 * noise2(xz * 9.0) + 0.04 * rip * detail(0.15);
		c *= mix(1.0, 0.92 + 0.16 * noise2(xz * 70.0), detail(0.015));
	} else if (code == ROCK) {
		float n = fbm2(xz * 3.0 + wp.y * 2.0);
		c *= 0.7 + 0.6 * n;
		float crack = smoothstep(0.03, 0.0, abs(noise3(wp * 9.0) - 0.5));
		c *= 1.0 - 0.35 * crack * detail(0.05);
	} else if (code == SETTS) {
		vec2 b = bond(xz.yx, vec2(0.05, 0.034), 0.005);
		float d = detail(0.035);
		c *= mix(1.0, 0.85 + 0.3 * b.y, d);
		c = mix(c, c * 0.55, b.x * d);
		rough = 0.75;
	} else if (code == MACADAM) {
		c *= 0.86 + 0.24 * fbm2(xz * 4.0);
		float g = noise2(xz * 80.0);
		c *= mix(1.0, 0.8 + 0.4 * g, detail(0.012));
		// Dark patches where it has been mended with tar.
		float mend = fbm2(xz * 2.2 + 31.0);
		c = mix(c, c * 0.7, smoothstep(0.64, 0.74, mend) * 0.7);
		// Fine cracks, here and there.
		float cr = abs(noise2(xz * 9.0 + 2.0) - 0.5);
		c *= 1.0 - 0.16 * smoothstep(0.012, 0.0, cr) * smoothstep(0.72, 0.8, noise2(xz * 2.3 + 8.0)) * detail(0.04);
	} else if (code == ASPHALT) {
		c *= 0.88 + 0.2 * fbm2(xz * 1.7);
		c *= mix(1.0, 0.9 + 0.2 * noise2(xz * 90.0), detail(0.01));
		// Aggregate: small pale stones in the black, round, scattered.
		vec2 ac = xz * 160.0;
		vec2 ai = floor(ac);
		vec2 af = fract(ac) - 0.5 - (vec2(hash2(ai + 2.2), hash2(ai + 6.1)) - 0.5) * 0.4;
		float agg = step(0.86, hash2(ai)) * smoothstep(0.32, 0.18, length(af));
		c = mix(c, c * 1.4, agg * detail(0.008) * 0.5);
		// Crack lines sealed with darker tar, and a few square patches.
		// (Short and faint: long ones read as scribbles across the road.)
		float cr = abs(noise2(xz * 7.0 + 4.0) - 0.5);
		float crack_here = smoothstep(0.72, 0.8, noise2(xz * 2.3 + 1.7));
		c *= 1.0 - 0.16 * smoothstep(0.012, 0.0, cr) * crack_here * detail(0.04);
		vec2 pg = floor(xz * 3.0);
		vec2 pf = abs(fract(xz * 3.0) - 0.5);
		float patch = step(0.9, hash2(pg + 7.0)) * step(max(pf.x, pf.y), 0.2 + 0.2 * hash2(pg));
		c *= 1.0 - 0.18 * patch;
		// Oil-darkened wheel paths.
		rough = 0.7;
	} else if (code == PAVING) {
		vec2 b = bond(xz, vec2(0.12, 0.12), 0.006);
		float d = detail(0.08);
		c *= mix(1.0, 0.92 + 0.16 * b.y, d);
		c = mix(c, c * 0.7, b.x * d);
		c *= 0.94 + 0.12 * noise2(xz * 20.0);
	} else if (code == PLANKS) {
		vec2 uv = wall_uv();
		float along = abs(wn.y) > 0.7 ? xz.x : uv.y;
		float p = along / 0.035;
		float id = floor(p);
		float d = detail(0.03);
		c *= mix(1.0, 0.82 + 0.3 * hash2(vec2(id, 1.7)), d);
		c *= mix(1.0, smoothstep(0.0, 0.12, fract(p)) * 0.35 + 0.65, d);
		c *= 0.9 + 0.2 * noise2(vec2(along * 6.0, (abs(wn.y) > 0.7 ? xz.y : uv.x) * 90.0));
	} else if (code == BRICK) {
		vec2 uv = wall_uv();
		vec2 b = bond(uv, vec2(0.05, 0.017), 0.0035);
		float d = detail(0.017);
		// Each brick a little different, a few burnt dark (clinkers) and a
		// few pale; the face of each brick mottled.
		float t = 0.88 + 0.24 * b.y;
		t *= b.y > 0.93 ? 0.68 : (b.y < 0.05 ? 1.18 : 1.0);
		c *= mix(1.0, t, d);
		c *= mix(1.0, 0.92 + 0.16 * noise2(uv * 220.0), detail(0.005));
		// Lime mortar, a shade back from the face.
		c = mix(c, vec3(0.36, 0.34, 0.31) * 0.62, b.x * d * 0.75);
		c *= 0.9 + 0.2 * fbm2(uv * 3.0);
		c = weather(c, uv, 1.0);
	} else if (code == SIDING) {
		vec2 uv = wall_uv();
		float p = fract(uv.y / 0.02);
		float d = detail(0.02);
		c *= mix(1.0, 0.72 + 0.28 * smoothstep(0.0, 0.25, p) + 0.06 * p, d);
		c *= 0.95 + 0.08 * noise2(uv * vec2(4.0, 50.0));
		c = weather(c, uv, 0.6);
	} else if (code == STONE) {
		vec2 uv = wall_uv();
		vec2 b = bond(uv, vec2(0.08, 0.04), 0.004);
		float d = detail(0.04);
		c *= mix(1.0, 0.82 + 0.34 * b.y, d);
		c = mix(c, c * 0.62, b.x * d);
		c *= 0.9 + 0.2 * noise2(uv * 30.0);
		c = weather(c, uv, 0.9);
	} else if (code == STUCCO) {
		vec2 uv = wall_uv();
		c *= 0.92 + 0.12 * fbm2(uv * 9.0) + 0.04 * noise2(uv * 60.0) * detail(0.02);
		// Weathering streaks below the eaves.
		c *= 1.0 - 0.08 * smoothstep(0.3, 0.9, noise2(vec2(uv.x * 25.0, uv.y * 2.0)));
		c = weather(c, uv, 1.2);
	} else if (code == SHINGLE || code == SLATE || code == TILE) {
		vec2 t = length(wn.xz) > 0.05 ? normalize(vec2(-wn.z, wn.x)) : vec2(1.0, 0.0);
		vec2 uv = vec2(dot(xz, t), wp.y / max(length(wn.xz), 0.3));
		bool slate = code == SLATE;
		vec2 size = code == TILE ? vec2(0.025, 0.022) : (slate ? vec2(0.04, 0.02) : vec2(0.028, 0.016));
		vec2 b = bond(uv, size, 0.002);
		float row = fract(uv.y / size.y);
		float d = detail(size.y);
		c *= mix(1.0, (slate ? 0.82 : 0.75) + 0.4 * b.y, d);
		// Each course's lower edge casts a thin shadow on the one below.
		c *= mix(1.0, 0.6 + 0.4 * smoothstep(0.0, 0.3, row), d);
		if (code == TILE) {
			c *= mix(1.0, 0.75 + 0.25 * abs(sin(uv.x / size.x * 3.14159)), d);
		}
		c *= 0.88 + 0.24 * fbm2(uv * 2.5);
		rough = slate ? 0.55 : 0.85;
	} else if (code == GLASS) {
		// Dark interior with the sky reflected toward grazing angles, a soft
		// gradient down the pane and a diagonal glint.
		vec3 v = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		float fres = pow(1.0 - abs(dot(v, wn)), 2.5);
		vec2 uv = wall_uv();
		vec3 sky = vec3(0.30, 0.40, 0.52);
		vec3 inside = c * 0.35;
		float grad = 0.75 + 0.25 * fract(uv.y / 0.12);
		c = mix(inside, sky * grad, 0.25 + 0.55 * fres);
		float glint = smoothstep(0.47, 0.5, fract(uv.x * 4.0 - uv.y * 3.0)) * smoothstep(0.53, 0.5, fract(uv.x * 4.0 - uv.y * 3.0));
		c += vec3(0.08) * glint * detail(0.05);
		rough = 0.08;
		spec = 1.0;
		// At night some rooms have a light on: warm glow, brighter toward
		// the top of the pane, a curtain edge on some.
		if (lights > 0.0 && seed < lights) {
			float y = fract(uv.y / 0.12);
			float curtain = step(0.5, fract(seed * 7.31)) * smoothstep(0.15, 0.1, abs(fract(uv.x * 6.0) - 0.5) - 0.3);
			float k = (0.7 + 0.5 * y) * (0.75 + 0.5 * fract(seed * 13.7)) * (1.0 - 0.5 * curtain);
			emit = window_tint * window_tint * k * 1.6;
			c = mix(c, window_tint * 0.3, 0.6);
		}
	} else if (code == CROP_GRAIN || code == CROP_ROW) {
		// A field through the year: stubble over winter, ploughed in April,
		// rows of shoots, green, ripening gold (grain) or tall green (corn),
		// then harvest stubble and the autumn ploughing.
		vec2 cell = floor(xz);
		bool along_x = fract(sin(dot(cell, vec2(41.3, 17.9))) * 9731.0) < 0.5;
		float u = along_x ? xz.y : xz.x;
		float pitch = code == CROP_GRAIN ? 0.045 : 0.12;
		float row = 0.5 + 0.5 * cos(u / pitch * 6.2832);
		float m = season;
		bool grain = code == CROP_GRAIN;
		vec3 soil = vec3(0.30, 0.22, 0.15);
		vec3 ploughed = mix(soil * 0.75, soil * 1.15, row);
		vec3 stubble = mix(vec3(0.60, 0.52, 0.34), vec3(0.48, 0.40, 0.26), row * 0.6);
		vec3 green = mix(vec3(0.30, 0.50, 0.18), vec3(0.40, 0.60, 0.24), noise2(xz * 3.0));
		vec3 gold = mix(vec3(0.80, 0.66, 0.30), vec3(0.88, 0.76, 0.40), noise2(xz * 4.0));
		float shoots = smoothstep(3.6, 5.2, m);
		float ripe = grain ? smoothstep(5.2, 6.3, m) : smoothstep(8.2, 9.2, m);
		float cut = grain ? smoothstep(6.8, 6.95, m) : smoothstep(9.6, 9.9, m);
		float plough = smoothstep(10.4, 10.9, m);
		vec3 col;
		if (m < 3.0) {
			col = mix(stubble, ploughed, 0.35); // winter: old stubble
		} else if (m < 3.4) {
			col = mix(mix(stubble, ploughed, 0.35), ploughed, (m - 3.0) / 0.4);
		} else if (cut > 0.0) {
			col = mix(stubble, ploughed, plough);
		} else {
			vec3 crop = mix(green, gold, ripe);
			// Young crops show soil between the rows.
			float cover = mix(row * 0.8, 1.0, smoothstep(4.6, 6.0, m));
			col = mix(ploughed, crop, shoots * cover);
		}
		c = to_linear(col) * (0.9 + 0.2 * noise2(xz * 9.0));
		rough = 0.95;
	} else if (code == WATER) {
		// A reservoir or basin: deep blue-green, the sky toward grazing
		// angles, slow ripples; skinned with grey ice in deep winter.
		vec3 v = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		float fres = pow(1.0 - abs(dot(v, vec3(0.0, 1.0, 0.0))), 3.0);
		float rip = noise2(xz * 14.0 + vec2(TIME * 0.3, -TIME * 0.2));
		c = mix(c * 0.8, vec3(0.42, 0.52, 0.62), 0.15 + 0.55 * fres) * (0.94 + 0.12 * rip);
		rough = 0.05;
		spec = 0.7;
		float ice = smoothstep(0.75, 0.95, snow);
		c = mix(c, vec3(0.62, 0.66, 0.70) * (0.9 + 0.1 * noise2(xz * 30.0)), ice);
		rough = mix(rough, 0.35, ice);
	} else if (code == LAMP) {
		emit = lamp_tint * lamp_tint * lamps * 4.0;
		rough = 0.3;
	} else if (code == TAIL) {
		// A tail lamp: red glass by day, lit after dark, bright when the
		// brakes are on.
		emit = c * (lamps * 3.0 + brake * (2.0 + 2.0 * lamps));
		rough = 0.3;
	} else if (code == SIGNAL) {
		// Amber, blinking on the side the vehicle is turning to.
		float on = (blink_side * side > 0.0) ? step(0.5, fract(TIME * 1.5 + blink_at)) : 0.0;
		c = mix(c * 0.55, vec3(1.0, 0.62, 0.12), on);
		emit = vec3(1.0, 0.42, 0.04) * on * (1.4 + 1.6 * lamps);
		rough = 0.3;
	} else if (code == NEON) {
		// Gas in a tube: its own colour, a little lit by day, vivid at night.
		emit = c * (0.35 + 3.5 * lamps);
		rough = 0.2;
	} else if (code == BACKLIT) {
		emit = c * lamp_tint * lamps * 0.9;
	} else if (code == METAL) {
		c *= 0.9 + 0.15 * noise2(xz * 20.0 + wp.y * 20.0);
		rough = 0.38;
		metal = 0.65;
	} else if (code == PAINT) {
		rough = 0.28;
		spec = 0.7;
		CLEARCOAT = 0.7;
		CLEARCOAT_ROUGHNESS = 0.15;
	} else if (code == CONCRETE) {
		vec2 uv = wall_uv();
		c *= 0.9 + 0.14 * fbm2(uv * 4.0) + 0.05 * noise2(uv * 50.0) * detail(0.02);
		vec2 f = abs(fract(uv / vec2(0.25, 0.2)) - 0.5);
		float seam = smoothstep(0.495, 0.5, max(f.x, f.y));
		c *= 1.0 - 0.18 * seam * detail(0.1);
		c = weather(c, uv, 1.3);
	} else if (code == BALLAST) {
		float g = noise2(xz * 70.0);
		c *= mix(1.0, 0.7 + 0.6 * g, detail(0.012));
		c *= 0.9 + 0.2 * noise2(xz * 6.0);
	} else if (code == TARROOF) {
		c *= 0.9 + 0.2 * fbm2(xz * 6.0);
		c *= mix(1.0, 0.85 + 0.3 * noise2(xz * 80.0), detail(0.012));
	} else if (code == FOLIAGE || code == LEAVES) {
		// Leaf clumps: lighter crowns, darker hollows.
		float n = noise3(wp * 22.0);
		float m = noise3(wp * 7.0);
		c *= mix(1.0, 0.72 + 0.5 * n, detail(0.04)) * (0.85 + 0.3 * m);
		c *= 0.9 + 0.25 * clamp(wn.y, 0.0, 1.0);
		rough = 0.95;
	} else if (code == FLOOD) {
		// Muddy floodwater: silt swirls, slow ripples, the sky in it.
		vec3 v = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		float fres = pow(1.0 - abs(dot(v, vec3(0.0, 1.0, 0.0))), 3.0);
		float swirl = fbm2(xz * 1.3 + vec2(TIME * 0.05, TIME * 0.03));
		float rip = noise2(xz * 9.0 + vec2(TIME * 0.4, -TIME * 0.3));
		vec3 mud = c * (0.8 + 0.4 * swirl);
		vec3 sky = vec3(0.30, 0.36, 0.42);
		c = mix(mud * 0.95, sky * 0.5, 0.05 + 0.2 * fres) * (0.92 + 0.16 * rip);
		rough = 0.22;
		spec = 0.3;
	} else if (code == BARK) {
		vec2 t = normalize(vec2(-wn.z, wn.x) + 1e-4);
		c *= 0.8 + 0.35 * noise2(vec2(dot(xz, t) * 120.0, wp.y * 12.0));
	}
	// Wear and renovation: grime, flaking paint, patched roofs, long grass
	// and boarded windows on run-down buildings; fresh paint and washed
	// glass on spruced-up ones.
	if (look > 0.5 && code != LEAVES && code != FOLIAGE && code != BARK && code != NEON && code != BACKLIT && code != LAMP) {
		vec2 uv = wall_uv();
		float lum = dot(c, vec3(0.3, 0.59, 0.11));
		if (look < 3.5) {
			float g = look / 3.0;
			// Flaking paint and patched roofs only once it is run down.
			float rot = clamp(look - 1.0, 0.0, 2.0) / 2.0;
			c = mix(c, vec3(lum), 0.3 * g);
			if (abs(wn.y) < 0.5) {
				float h = wp.y - base_y;
				float streak = smoothstep(0.45, 0.85, noise2(vec2(uv.x * 38.0, uv.y * 2.0)));
				c *= 1.0 - g * (0.22 * streak * detail(0.03) + 0.18 * smoothstep(0.08, 0.0, h));
				if (code == SIDING || code == PAINT || code == STUCCO || code == PLAIN || code == PLANKS) {
					// Small flecks of bare grey wood, darker than light paint and
					// a little lighter than dark stain.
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
				c = mix(c, mix(vec3(0.40, 0.36, 0.18), vec3(0.30, 0.24, 0.16), n), 0.55 * g);
			}
			if (code == GLASS) {
				float boarded = look > 2.5 ? 0.75 : (look > 1.5 ? 0.2 : 0.0);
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
				rough = 0.04;
			} else if (code == GRASS) {
				c = mix(c, vec3(0.14, 0.34, 0.09), 0.2);
			}
		}
	}
	// Autumn: broadleaf crowns (lighter greens than the pines) turn.
	if (autumn > 0.0 && code == LEAVES) {
		// Each tree turns at its own pace and to its own colour: maples red,
		// some orange, elms and birches yellow; a little patchy within.
		float t = seed_tree;
		float k = clamp(autumn * (0.55 + 0.9 * fract(t * 7.13)), 0.0, 1.0);
		vec3 fall = t < 0.3 ? vec3(0.62, 0.13, 0.05) : (t < 0.62 ? vec3(0.82, 0.38, 0.06) : vec3(0.86, 0.66, 0.12));
		fall *= 0.8 + 0.4 * noise3(wp * 18.0);
		c = mix(c, fall, k * (0.75 + 0.25 * noise3(wp * 9.0)));
	}
	// Snow on everything facing the sky; roads and paving are cleared to
	// slush, water and glass stay clear.
	if (snow > 0.0 && wn.y > 0.35 && code != GLASS && code != FLOOD && code != WATER && code != PAINT && code != METAL) {
		float cover = snow * smoothstep(0.35, 0.8, wn.y);
		bool street = code == SETTS || code == ASPHALT || code == MACADAM || code == PAVING || code == DIRT || code == BALLAST;
		if (street) {
			cover *= 0.45 * smoothstep(0.3, 0.7, noise2(xz * 7.0));
		}
		// Patchy at the edges of the season, wind-drifted, thin on steep rock.
		float drift = fbm2(xz * 1.7 + 11.0);
		cover *= smoothstep(0.0, 0.35, snow + drift * 0.6 - 0.3);
		if (code == FOLIAGE || code == LEAVES) {
			cover *= 0.75 * smoothstep(0.3, 0.7, noise3(wp * 25.0));
		}
		vec3 white = vec3(0.86, 0.89, 0.93) * (0.92 + 0.08 * noise2(xz * 40.0));
		c = mix(c, street ? vec3(0.55, 0.55, 0.56) : white, clamp(cover, 0.0, 1.0));
		rough = mix(rough, 0.6, cover);
	}
	// Wet after rain: streets, paving and roofs darken and shine, walls
	// and grass less; puddles stand in the hollows of the streets.
	if (wet > 0.0 && code != WATER && code != FLOOD && code != GLASS && code != LAMP && code != NEON) {
		bool street = code == SETTS || code == ASPHALT || code == MACADAM || code == PAVING || code == DIRT || code == BALLAST || code == CONCRETE;
		bool roof = code == SHINGLE || code == SLATE || code == TILE || code == TARROOF || code == METAL;
		bool green = code == GRASS || code == FOLIAGE || code == LEAVES || code == CROP_GRAIN || code == CROP_ROW;
		float k = wet * (street ? 1.0 : (roof ? 0.8 : (green ? 0.3 : 0.45))) * (1.0 - snow);
		c *= 1.0 - 0.38 * k;
		rough = mix(rough, street ? 0.22 : 0.4, k);
		spec = mix(spec, 0.65, k);
		if (street && wn.y > 0.85) {
			float puddle = smoothstep(0.56, 0.66, fbm2(xz * 4.0 + 3.7)) * k;
			c = mix(c, c * 0.55, puddle);
			rough = mix(rough, 0.04, puddle);
			spec = mix(spec, 0.9, puddle);
		}
	}
	ALBEDO = c;
	ROUGHNESS = rough;
	METALLIC = metal;
	SPECULAR = spec;
	// Street lamps and lit windows, from the map of light. It's read a
	// little out along the way a surface faces, so a wall facing a lamp
	// catches its light and one facing away doesn't. Lamps light walls
	// and cars up to about their own height (not roofs); windows mostly
	// the ground in front of them.
	if (lamps > 0.0 || lights > 0.0) {
		vec2 span = vec2(textureSize(glow, 0)) * glow_step;
		vec2 gl = texture(glow, (wp.xz + wn.xz * 0.12) / span).rg;
		if (gl.r + gl.g > 0.002) {
			float up = textureSize(heights, 0).x > 1 ? wp.y - ground_at(wp.xz) : 0.0;
			float face = 0.55 + 0.45 * max(wn.y, 0.0);
			float lamp_k = gl.r * (1.0 - smoothstep(0.2, 0.55, up)) * face * lamps;
			float win_k = gl.g * (1.0 - smoothstep(0.04, 0.3, up)) * face * lights;
			emit += ALBEDO * (lamp_tint * lamp_k * 0.8 + window_tint * window_tint * win_k * 3.2);
		}
	}
	// Moving lights fall on whatever faces them, up to a little above
	// their own height.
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
			float facing = clamp(dot(wn, normalize(d)) * 0.7 + 0.3, 0.0, 1.0);
			lit += pool_tint[i].rgb * (fall * facing);
		}
		emit += ALBEDO * min(lit, vec3(1.6)) * lamps * 1.4;
	}
	EMISSION = emit;
}
