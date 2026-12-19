// Organic volumetric flickering fire shader: smooth upward-scrolling 3D
// turbulence bends multi-tongued flame meshes dynamically, Fresnel edge
// softening turns geometric silhouettes into soft gaseous fire, and a rich
// amber-gold -> vivid orange -> deep crimson ramp keeps saturated fiery tone
// without blowing out to solid white.
shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_disabled, unshaded;

varying vec3 wp;
varying float h_frac;
varying float flicker;

float hash(vec3 p) {
	p = fract(p * 0.3183099 + 0.1);
	p *= 17.0;
	return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

float noise(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(
		mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
		mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y),
		f.z
	);
}

float fbm(vec3 p) {
	float s = 0.0;
	float a = 0.55;
	for (int k = 0; k < 3; k++) {
		s += a * noise(p);
		p = p * 2.15 + vec3(2.7, 4.3, 1.9);
		a *= 0.5;
	}
	return s;
}

void vertex() {
	float hf = clamp(VERTEX.y / 0.44, 0.0, 1.0);
	h_frac = hf;
	vec3 w0 = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// Upward-racing turbulence bends the flame tips in the breeze while keeping the base anchored.
	float t = TIME * 5.6;
	float sway_x = (fbm(vec3(w0.x * 3.4, w0.y * 2.6 - t, w0.z * 3.4)) - 0.48) * 0.18 * hf * hf;
	float sway_z = (fbm(vec3(w0.x * 3.4 + 11.3, w0.y * 2.6 - t * 1.15, w0.z * 3.4 + 5.7)) - 0.48) * 0.18 * hf * hf;
	float stretch = 1.0 + (sin(t * 1.8 + w0.x * 5.0 + w0.z * 3.7) * 0.12) * hf;
	VERTEX.x += sway_x;
	VERTEX.z += sway_z;
	VERTEX.y *= stretch;
	wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	flicker = fbm(vec3(wp.x * 7.0, wp.y * 6.0 - TIME * 8.0, wp.z * 7.0));
}

void fragment() {
	float turb = fbm(vec3(wp.x * 10.0, wp.y * 8.0 - TIME * 9.0, wp.z * 10.0));
	float fine = noise(vec3(wp.x * 22.0, wp.y * 18.0 - TIME * 13.5, wp.z * 22.0));
	float lick = 0.65 * turb + 0.35 * fine;

	// Fresnel thickness: hot & dense in the center of each tongue, soft & wispy at silhouette edges!
	float ndv = abs(dot(normalize(NORMAL), normalize(VIEW)));
	float fres = smoothstep(0.06, 0.72, ndv);

	// Dissolve the upper flame and edges into delicate licking tongues.
	float body = (1.0 - h_frac * 0.84) * (0.30 + 1.05 * lick) * (0.35 + 0.65 * fres);
	float alpha = smoothstep(0.22, 0.60, body);
	if (alpha < 0.02) {
		discard;
	}

	// Rich fiery incandescent ramp: compact golden core -> vivid deep orange -> fiery crimson tips.
	vec3 core = vec3(1.00, 0.80, 0.22);
	vec3 mid  = vec3(0.98, 0.28, 0.02);
	vec3 tip  = vec3(0.72, 0.05, 0.01);

	float heat = clamp((1.0 - h_frac) * 0.62 + fres * 0.26 + lick * 0.26 - 0.30, 0.0, 1.0);
	vec3 col = heat > 0.62 ? mix(mid, core, (heat - 0.62) / 0.38) : mix(tip, mid, heat / 0.62);

	// Tasteful HDR boost (strong enough to glow warmly at night without washing out to white).
	ALBEDO = col * (1.12 + 0.42 * flicker);
	ALPHA = alpha * COLOR.a * 0.90;
}
