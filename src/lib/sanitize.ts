/** Sanitiza HTML que llega de archivos externos (p.ej. notas del Builder de SQX)
 * antes de insertarlo con `dangerouslySetInnerHTML`.
 *
 * Elimina etiquetas peligrosas (script, iframe, object, embed, link, style,
 * form…) y atributos que puedan ejecutar código (`on*`, `href`/`src` con
 * `javascript:`). Conserva el formato simple (b, i, u, div, br, ul, li…).
 */
export function sanitizeHtml(html: string): string {
  if (typeof DOMParser === "undefined") {
    return "";
  }

  const doc = new DOMParser().parseFromString(html, "text/html");

  const DANGEROUS_TAGS = [
    "script",
    "iframe",
    "object",
    "embed",
    "link",
    "meta",
    "base",
    "style",
    "form",
    "input",
    "button",
    "textarea",
    "select",
    "option",
    "template",
    "svg",
    "math",
  ];
  for (const tag of DANGEROUS_TAGS) {
    doc.querySelectorAll(tag).forEach((node) => node.remove());
  }

  doc.querySelectorAll("*").forEach((el) => {
    for (const attr of Array.from(el.attributes)) {
      const name = attr.name.toLowerCase();
      const value = attr.value.trim().toLowerCase();
      if (
        name.startsWith("on") ||
        ((name === "href" || name === "src" || name === "xlink:href") &&
          value.startsWith("javascript:")) ||
        (name === "style" && /expression\s*\(|javascript\s*:/i.test(value))
      ) {
        el.removeAttribute(attr.name);
      }
    }
  });

  return doc.body.innerHTML;
}