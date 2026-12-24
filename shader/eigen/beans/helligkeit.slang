#version 450
// roehre – eigener Pass hinter crt-beans: Maskenstärke und Helligkeitsausgleich in linearem Licht.
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// crt-beans (MIT) hat keinen Regler für die Gesamthelligkeit; Maske und Zeilenlücken
// verdunkeln das Bild gegenüber dem sauberen Bild (gemessen, roehre-pruefstand helligkeit:
// 75-%-Weiß 86 %, 40-%-Grau 76 %). Dieser Pass hebt es an, wie brightboost bei guest.
// Er liest das Bild Punkt für Punkt (gleiche Größe), dekodiert mit der Ausgabekurve von
// crt-beans, verstärkt, begrenzt auf 1 und kodiert wieder.
//
// Maskenstärke: crt-beans zeichnet reine Rot-, Grün- und Blaustreifen, bei 3–5 Pixeln je Tripel
// also ein grelles Streifenmuster. Das Muster wiederholt sich genau alle `roehre_maske_px`
// Pixel; das Mittel über diese Breite ist deshalb das Bild ohne Maske, und der Regler mischt
// zwischen beiden.

layout(push_constant) uniform Push
{
	vec4 SourceSize;
	vec4 OutputSize;
	float roehre_verstaerkung;
	float roehre_kurve;
	float roehre_maske_px;
	float roehre_maske_hell;
	float roehre_maske_dunkel;
} params;

#pragma parameter roehre_verstaerkung "roehre: Verstärkung (linear)" 1.0 0.5 2.0 0.01
#pragma parameter roehre_kurve "roehre: Kurve (0 sRGB, 1 Gamma 2,2)" 1.0 0.0 1.0 1.0
#pragma parameter roehre_maske_px "roehre: Pixel je Tripel (0 = Maske unverändert)" 0.0 0.0 5.0 1.0
#pragma parameter roehre_maske_hell "roehre: Maskenstärke hell" 1.0 0.0 1.5 0.025
#pragma parameter roehre_maske_dunkel "roehre: Maskenstärke dunkel" 1.0 0.0 1.5 0.025

layout(std140, set = 0, binding = 0) uniform UBO
{
	mat4 MVP;
} global;

#pragma stage vertex
layout(location = 0) in vec4 Position;
layout(location = 1) in vec2 TexCoord;
layout(location = 0) out vec2 vTexCoord;

void main()
{
   gl_Position = global.MVP * Position;
   vTexCoord = TexCoord;
}

#pragma stage fragment
layout(location = 0) in vec2 vTexCoord;
layout(location = 0) out vec4 FragColor;
layout(set = 0, binding = 2) uniform sampler2D Source;

vec3 dekodieren(vec3 c) {
   if (params.roehre_kurve > 0.5) return pow(c, vec3(2.2));
   return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c));
}

vec3 kodieren(vec3 c) {
   if (params.roehre_kurve > 0.5) return pow(c, vec3(1.0 / 2.2));
   return mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), c));
}

vec3 lies(int x, int y) {
   x = clamp(x, 0, int(params.SourceSize.x) - 1);
   return dekodieren(texelFetch(Source, ivec2(x, y), 0).rgb);
}

void main()
{
   ivec2 p = ivec2(vTexCoord * params.SourceSize.xy);
   vec3 l = lies(p.x, p.y);
   int n = int(params.roehre_maske_px + 0.5);
   if (n > 1) {
      // Genau eine Periode um das Pixel; bei geraden Breiten zählen die Ränder halb
      int h = n / 2;
      float rand = (n % 2 == 0) ? 0.5 : 1.0;
      vec3 ohne = vec3(0.0);
      for (int i = -h; i <= h; i++) ohne += lies(p.x + i, p.y) * (abs(i) == h ? rand : 1.0);
      ohne /= float(n);
      float hell = kodieren(vec3(max(ohne.r, max(ohne.g, ohne.b)))).r;
      l = max(mix(ohne, l, mix(params.roehre_maske_dunkel, params.roehre_maske_hell, hell)), 0.0);
   }
   l = clamp(l * params.roehre_verstaerkung, 0.0, 1.0);
   FragColor = vec4(kodieren(l), 1.0);
}
