import type { Dictionary } from "../types";

const pt: Dictionary = {
	meta: {
		title: "Yomi — Um leitor e editor de desktop para o Standard.site",
		description: "Yomi é um leitor e editor de desktop para o Standard.site no AT Protocol.",
	},
	nav: {
		mainLabel: "Navegação principal",
		features: "Recursos",
		github: "GitHub",
		themeToggle: "Alternar tema de cores",
		languageLabel: "Alterar idioma",
	},
	hero: {
		eyebrow: "Um leitor e editor de desktop para o Standard.site",
		titleLine1: "Leia a rede aberta",
		titleLine2: "Escreva no seu PDS",
		descriptionLead: "Yomi",
		description:
			" é um leitor e editor de desktop para o Standard.site no AT Protocol. Acompanhe textos longos publicados na rede, escreva em um editor focado e publique direto no seu PDS.",
		viewOnGithub: "Ver no GitHub",
		exploreFeatures: "Explorar recursos",
		stack: [
			{ name: "backend/", role: "Tauri, Rust, SQLite" },
			{ name: "frontend/", role: "Interface SvelteKit" },
			{ name: "lexicons/", role: "Esquemas app.yomi.*" },
		],
	},
	featuresHeading: "O que o Yomi reúne",
	featuresDescription:
		"Descoberta, leitura, rascunho e publicação em um único aplicativo de desktop nativo.",
	features: [
		{
			title: "Leitor",
			description:
				"Acompanhe, descubra, pesquise, salve e leia artigos longos da rede AT Protocol.",
			items: [
				"Feeds Seguindo, Descobrir, Não lidos e Favoritos",
				"Busca local em texto completo e busca no índice global",
				"Sumário, imagens de capa e progresso de leitura",
				"Conteúdo rico do Standard.site, Mochott e outros",
			],
		},
		{
			title: "Editor",
			description:
				"Escreva com editor em blocos, editor Markdown ou pré-visualização e publique no PDS do autor.",
			items: [
				"Comandos de barra, tabelas, blocos de código e cartões de link",
				"Upload de imagens por arrastar e soltar como blobs do PDS",
				"Rascunhos locais com histórico e restauração de versão",
				"Entrega para publicações do Standard.site e Mochott",
			],
		},
		{
			title: "Contas e sincronização",
			description:
				"Use várias contas com sessões seguras, sincronização em segundo plano e integração nativa com o desktop.",
			items: [
				"Login com AT Protocol OAuth 2.1 ou senha de aplicativo",
				"Sessões salvas no chaveiro do sistema operacional",
				"Sincronização em segundo plano com contagem de não lidos na bandeja",
				"Notificações de desktop para novos artigos",
			],
		},
		{
			title: "Portabilidade",
			description:
				"Traga textos existentes e exporte seus dados locais em formatos abertos.",
			items: [
				"Exportação em ZIP Markdown ou JSON",
				"Importação de Markdown, WordPress WXR, RSS, Atom e WhiteWind",
				"Temas claro, escuro e do sistema",
				"Interface traduzida em sete idiomas",
			],
		},
	],
	openProtocols: {
		heading: "Construído sobre protocolos abertos",
		description:
			"Os artigos publicados ficam no PDS do autor. O Yomi lê e grava registros do Standard.site e Mochott via AT Protocol, com armazenamento local em SQLite.",
		cta: "Ler o código-fonte no GitHub",
	},
	support: {
		heading: "Apoiar o Yomi",
	},
	footer: {
		tagline: "Yomi — um leitor e editor de desktop para o Standard.site no AT Protocol.",
		licensePrefix: "Código aberto sob",
		licenseSuffix: "",
	},
	preview: {
		label: "Prévia do leitor Yomi",
		home: "— Seguindo",
		synced: "Sincronizado",
		following: "Seguindo",
		itemCount: "200 itens",
		articles: [
			{
				title: "Criando um leitor de desktop para o Standard.site",
				meta: "yomi.rmc-8.com · 10 min de leitura",
			},
			{
				title: "Publicando no Standard.site pelo Yomi",
				meta: "yomi.rmc-8.com · 6 min de leitura",
			},
			{ title: "Lendo artigos longos do seu PDS", meta: "yomi.rmc-8.com · 12 min de leitura" },
		],
		body1:
			"O Yomi mantém a lista de artigos por perto e deixa o restante da janela para o texto. Ele lê documentos do Standard.site do PDS do autor e guarda uma cópia local no SQLite para uma busca rápida.",
		body2:
			"Os rascunhos ficam locais durante a escrita e são publicados como registros site.standard.document. Perfis e artigos do Mochott também são compatíveis.",
		mirror: "Espelho no Mochott",
	},
};

export default pt;
