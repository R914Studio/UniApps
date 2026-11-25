// UniTV sharpness: contrast-adaptive sharpening after scaling, after AMD's
// FidelityFX CAS (MIT licence). It sharpens soft edges more than ones that
// are already crisp, so it doesn't add halos or grain. Nine texture reads
// per output pixel: next to nothing for any graphics card.

//!PARAM sharpness
//!DESC How strong (0 = off, 1 = strongest)
//!TYPE float
//!MINIMUM 0.0
//!MAXIMUM 1.0
0.0

//!HOOK SCALED
//!BIND HOOKED
//!DESC UniTV sharpness
//!WHEN sharpness 0 >

vec4 hook() {
    vec3 a = HOOKED_texOff(vec2(-1.0, -1.0)).rgb;
    vec3 b = HOOKED_texOff(vec2( 0.0, -1.0)).rgb;
    vec3 c = HOOKED_texOff(vec2( 1.0, -1.0)).rgb;
    vec3 d = HOOKED_texOff(vec2(-1.0,  0.0)).rgb;
    vec4 center = HOOKED_texOff(vec2(0.0, 0.0));
    vec3 e = center.rgb;
    vec3 f = HOOKED_texOff(vec2( 1.0,  0.0)).rgb;
    vec3 g = HOOKED_texOff(vec2(-1.0,  1.0)).rgb;
    vec3 h = HOOKED_texOff(vec2( 0.0,  1.0)).rgb;
    vec3 i = HOOKED_texOff(vec2( 1.0,  1.0)).rgb;

    // Soft min and max of the neighbourhood (cross plus corners).
    vec3 mn = min(min(min(d, e), min(f, b)), h);
    mn += min(mn, min(min(a, c), min(g, i)));
    vec3 mx = max(max(max(d, e), max(f, b)), h);
    mx += max(mx, max(max(a, c), max(g, i)));

    // How much room there is to sharpen without clipping.
    vec3 amp = clamp(min(mn, 2.0 - mx) / max(mx, vec3(1e-5)), 0.0, 1.0);
    amp = sqrt(amp);

    float peak = -1.0 / mix(8.0, 5.0, clamp(sharpness, 0.0, 1.0));
    vec3 w = amp * peak;
    vec3 rgb = (b * w + d * w + f * w + h * w + e) / (1.0 + 4.0 * w);
    return vec4(clamp(rgb, 0.0, 1.0), center.a);
}
