import type { Dictionary } from "../types";

const es: Dictionary = {
	meta: {
		title: "Yomi — Un lector y editor de escritorio para Standard.site",
		description: "Yomi es un lector y editor de escritorio para Standard.site en AT Protocol.",
	},
	nav: {
		mainLabel: "Navegación principal",
		features: "Funciones",
		github: "GitHub",
		themeToggle: "Cambiar tema de color",
		languageLabel: "Cambiar idioma",
	},
	hero: {
		eyebrow: "Un lector y editor de escritorio para Standard.site",
		titleLine1: "Lee la red abierta",
		titleLine2: "Escribe en tu PDS",
		descriptionLead: "Yomi",
		description:
			" es un lector y editor de escritorio para Standard.site en AT Protocol. Sigue textos largos de toda la red, redacta en un editor concentrado y publica directamente en tu PDS.",
		viewOnGithub: "Ver en GitHub",
		exploreFeatures: "Explorar funciones",
		stack: [
			{ name: "backend/", role: "Tauri, Rust, SQLite" },
			{ name: "frontend/", role: "Interfaz SvelteKit" },
			{ name: "lexicons/", role: "Esquemas app.yomi.*" },
		],
	},
	featuresHeading: "Lo que reúne Yomi",
	featuresDescription:
		"Descubrir, leer, redactar y publicar en una sola aplicación de escritorio nativa.",
	features: [
		{
			title: "Lector",
			description:
				"Sigue, descubre, busca, guarda y lee artículos largos de la red AT Protocol.",
			items: [
				"Feeds Siguiendo, Descubrir, Sin leer y Guardados",
				"Búsqueda local de texto completo y búsqueda en el índice global",
				"Índice, imágenes de portada y progreso de lectura",
				"Contenido enriquecido de Standard.site, Mochott y más",
			],
		},
		{
			title: "Editor",
			description:
				"Escribe con editor de bloques, editor Markdown o vista previa y publica en el PDS del autor.",
			items: [
				"Comandos con barra, tablas, bloques de código y tarjetas de enlace",
				"Subida de imágenes por arrastrar y soltar como blobs del PDS",
				"Borradores locales con historial y restauración de versiones",
				"Entrega a publicaciones de Standard.site y Mochott",
			],
		},
		{
			title: "Cuentas y sincronización",
			description:
				"Usa varias cuentas con sesiones seguras, sincronización en segundo plano e integración nativa con el escritorio.",
			items: [
				"Inicio de sesión con AT Protocol OAuth 2.1 o contraseña de aplicación",
				"Sesiones guardadas en el llavero del sistema operativo",
				"Sincronización en segundo plano con contador de no leídos en la bandeja",
				"Notificaciones de escritorio para artículos nuevos",
			],
		},
		{
			title: "Portabilidad",
			description:
				"Importa tus textos actuales y exporta tus datos locales en formatos abiertos.",
			items: [
				"Exportación como ZIP de Markdown o JSON",
				"Importación de Markdown, WordPress WXR, RSS, Atom y WhiteWind",
				"Temas claro, oscuro y del sistema",
				"Interfaz traducida a siete idiomas",
			],
		},
	],
	openProtocols: {
		heading: "Construido sobre protocolos abiertos",
		description:
			"Los artículos publicados viven en el PDS del autor. Yomi lee y escribe registros de Standard.site y Mochott mediante AT Protocol, con almacenamiento local en SQLite.",
		cta: "Leer el código en GitHub",
	},
	support: {
		heading: "Apoyar a Yomi",
	},
	footer: {
		tagline: "Yomi — un lector y editor de escritorio para Standard.site en AT Protocol.",
		licensePrefix: "Código abierto bajo",
		licenseSuffix: "",
	},
	preview: {
		label: "Vista previa del lector Yomi",
		home: "— Siguiendo",
		synced: "Sincronizado",
		following: "Siguiendo",
		itemCount: "200 elementos",
		articles: [
			{
				title: "Creando un lector de escritorio para Standard.site",
				meta: "yomi.rmc-8.com · 10 min de lectura",
			},
			{
				title: "Publicando en Standard.site desde Yomi",
				meta: "yomi.rmc-8.com · 6 min de lectura",
			},
			{
				title: "Leyendo artículos largos desde tu PDS",
				meta: "yomi.rmc-8.com · 12 min de lectura",
			},
		],
		body1:
			"Yomi mantiene la lista de artículos cerca y deja el resto de la ventana para el texto. Lee documentos de Standard.site desde el PDS del autor y guarda una copia local en SQLite para una búsqueda rápida.",
		body2:
			"Los borradores se quedan en local mientras escribes y se publican como registros site.standard.document. También se admiten perfiles y artículos de Mochott.",
		mirror: "Espejo en Mochott",
	},
};

export default es;
