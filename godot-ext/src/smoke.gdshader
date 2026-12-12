// Soft billowing smoke and steam puffs: 3D noise vertex displacement turns
// low-poly spheres into irregular rising plumes, and animated FBM edge
// dissolution scatters sunlight along the top while keeping undersides soft.
shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_back, diffuse_lambert_wrap, specular_disabled;

varying vec3 wp;
varying vec3 wn;
varying float puff;
/// 1 by day, toward 0 at night (smoke only glows in daylight).
uniform float day = 1.0;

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
		p = p * 2.07 + vec3(3.1, 1.7, 5.3);
		a *= 0.5;
	}
	return s;
}

void vertex() {
	vec3 w0 = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// Billow outward with animated 3D turbulence so spheres break into organic curls.
	float n = fbm(w0 * 7.5 + vec3(0.0, -TIME * 0.55, 0.0));
	float disp = (n - 0.45) * 0.38;
	VERTEX += NORMAL * disp;
	wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	wn = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	puff = n;
}

void fragment() {
	float facing = clamp(dot(NORMAL, VIEW), 0.0, 1.0);
	float n = fbm(wp * 13.0 + vec3(0.0, -TIME * 0.45, 0.0));
	float fine = noise(wp * 36.0 + vec3(TIME * 0.25, -TIME * 0.65, 0.0));
	float billow = 0.65 * n + 0.35 * fine;
	float soft = smoothstep(0.08, 0.84, pow(facing, 1.25) * (0.55 + 0.85 * billow));
	vec3 base = pow(COLOR.rgb, vec3(2.2));
	// Sunlit top/rim vs cooler shaded underside.
	float sun_lit = clamp(wn.y * 0.5 + 0.5, 0.0, 1.0);
	vec3 c = mix(base * 0.72, base * 1.12, sun_lit * (0.65 + 0.35 * puff));
	c = mix(c, c * 0.82, billow * 0.35);
	ALBEDO = c;
	EMISSION = c * (0.36 + 0.16 * sun_lit) * day;
	ALPHA = COLOR.a * soft * 0.92;
	ROUGHNESS = 1.0;
}
