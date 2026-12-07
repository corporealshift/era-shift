// Soft smoke and steam puffs: fade toward the silhouette and break the
// edge up with noise, so low-poly spheres read as billowing smoke.
shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_back, diffuse_lambert_wrap, specular_disabled;

varying vec3 wp;
/// 1 by day, toward 0 at night (smoke only glows in daylight).
uniform float day = 1.0;

void vertex() {
	wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

float hash(vec3 p) {
	p = fract(p * 0.3183099 + 0.1);
	p *= 17.0;
	return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

float noise(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
		mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

void fragment() {
	float facing = clamp(dot(NORMAL, VIEW), 0.0, 1.0);
	float n = noise(wp * 18.0 + vec3(0.0, -TIME * 0.4, 0.0)) * 0.6 + noise(wp * 45.0) * 0.4;
	float soft = smoothstep(0.1, 0.85, facing * (0.65 + 0.7 * n));
	vec3 c = pow(mix(COLOR.rgb, COLOR.rgb * 0.85, n), vec3(2.2));
	ALBEDO = c;
	// Light scatters through smoke: never let its shaded side go dark.
	EMISSION = c * 0.45 * day;
	ALPHA = COLOR.a * soft;
	ROUGHNESS = 1.0;
}
