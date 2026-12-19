// Animated pressurized firehose water stream: fast rushing whitewater foam
// streaks race from the nozzle (z=0) to the target (z=1), fanning into soft
// misty spray at the tip with Fresnel edge softening.
shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_disabled;

varying float z_frac;

float hash(vec2 p) {
	return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
}

float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(
		mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
		mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x),
		f.y
	);
}

void vertex() {
	z_frac = clamp(VERTEX.z, 0.0, 1.0);
	// Slight lively nozzle turbulence along the jet arc.
	float wobble = sin(TIME * 18.0 - z_frac * 10.0) * 0.006 * z_frac;
	VERTEX.x += wobble;
	VERTEX.y += cos(TIME * 15.0 - z_frac * 8.0) * 0.004 * z_frac;
}

void fragment() {
	float angle = atan(NORMAL.y, NORMAL.x);
	// High-velocity foam streaks racing forward from nozzle toward fire!
	float streak = noise(vec2(angle * 3.0, z_frac * 9.0 - TIME * 12.0));
	float mist = noise(vec2(angle * 6.0 + 3.1, z_frac * 18.0 - TIME * 16.0));
	float foam = clamp(0.55 * streak + 0.45 * mist + z_frac * 0.35, 0.0, 1.0);

	float ndv = abs(dot(normalize(NORMAL), normalize(VIEW)));
	float edge = smoothstep(0.08, 0.65, ndv);

	// Solid icy-blue core near nozzle -> foamy misty white spray hitting the blaze.
	vec3 water_col = mix(vec3(0.62, 0.84, 0.98), vec3(0.96, 0.98, 1.0), foam);
	ALBEDO = water_col;
	EMISSION = water_col * (0.22 + 0.14 * foam);
	ROUGHNESS = 0.25;

	float tip_fade = smoothstep(1.0, 0.78, z_frac);
	float base_fade = smoothstep(0.0, 0.05, z_frac);
	ALPHA = (0.34 + 0.42 * foam) * edge * tip_fade * base_fade;
}
