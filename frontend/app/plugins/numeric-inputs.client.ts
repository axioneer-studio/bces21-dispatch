/**
 * Champs numériques (`type="number"`) : seuls les chiffres passent, comme dans
 * un champ texte réservé aux nombres. Firefox, contrairement à Chrome, laisse
 * sinon taper ou coller des lettres. Virgule ou point seulement si le champ
 * accepte les décimales (`step` non entier), signe moins seulement si `min`
 * autorise les négatifs. Les flèches sont masquées dans main.css.
 */
function allowedPattern(input: HTMLInputElement) {
  const step = input.step === "" || input.step === "any" ? "any" : Number(input.step);
  const decimals = step === "any" || !Number.isInteger(step);
  const negative = input.min === "" || Number(input.min) < 0;
  // Le « - » se met en dernier dans la classe : il y reste un caractère simple.
  const allowed = `0-9${decimals ? ".," : ""}${negative ? "-" : ""}`;
  return new RegExp(`^[${allowed}]*$`);
}

export default defineNuxtPlugin(() => {
  document.addEventListener(
    "beforeinput",
    (event) => {
      const input = event.target;
      if (!(input instanceof HTMLInputElement) || input.type !== "number") return;
      // Collage : le texte est dans dataTransfer selon le navigateur.
      const text = event.data ?? event.dataTransfer?.getData("text/plain") ?? "";
      if (!text) return; // Effacement, annulation… : toujours permis.
      if (!allowedPattern(input).test(text)) event.preventDefault();
    },
    true,
  );
});
