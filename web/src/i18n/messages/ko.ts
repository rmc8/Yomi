import type { Dictionary } from "../types";

const ko: Dictionary = {
	meta: {
		title: "Yomi — Standard.site를 위한 데스크톱 리더 및 에디터",
		description: "Yomi는 AT Protocol의 Standard.site를 읽고 쓰기 위한 데스크톱 앱입니다.",
	},
	nav: {
		mainLabel: "주요 내비게이션",
		features: "기능",
		github: "GitHub",
		themeToggle: "색상 테마 전환",
		languageLabel: "언어 변경",
	},
	hero: {
		eyebrow: "Standard.site를 읽고 쓰는 데스크톱 앱",
		titleLine1: "열린 네트워크를 읽습니다.",
		titleLine2: "내 PDS에 씁니다.",
		descriptionLead: "Yomi",
		description:
			"는 AT Protocol의 Standard.site를 읽고 쓰기 위한 데스크톱 앱입니다. 네트워크 곳곳의 긴 글을 팔로우하고, 집중할 수 있는 에디터에서 초안을 쓰고, 곧바로 PDS에 게시할 수 있습니다.",
		viewOnGithub: "GitHub에서 보기",
		exploreFeatures: "기능 살펴보기",
		stack: [
			{ name: "backend/", role: "Tauri, Rust, SQLite" },
			{ name: "frontend/", role: "SvelteKit UI" },
			{ name: "lexicons/", role: "app.yomi.* 스키마" },
		],
	},
	featuresHeading: "Yomi가 한곳에 모은 것",
	featuresDescription: "발견, 읽기, 초안 작성, 게시를 하나의 네이티브 데스크톱 앱에 담았습니다.",
	features: [
		{
			title: "리더",
			description:
				"AT Protocol 네트워크의 긴 글을 팔로우하고, 발견하고, 검색하고, 북마크하며 읽을 수 있습니다.",
			items: [
				"팔로우, 발견, 읽지 않음, 북마크 피드",
				"로컬 전문 검색과 글로벌 인덱스 검색",
				"목차, 커버 이미지, 읽기 진행률",
				"Standard.site, Mochott 등 리치 콘텐츠 표시",
			],
		},
		{
			title: "에디터",
			description:
				"블록 에디터, Markdown 에디터, 미리보기로 작성한 뒤 작성자의 PDS에 게시할 수 있습니다.",
			items: [
				"슬래시 명령, 표, 코드 블록, 링크 카드",
				"드래그 앤 드롭으로 이미지를 PDS BLOB으로 업로드",
				"히스토리와 버전 복원을 지원하는 로컬 초안",
				"Standard.site Publication과 Mochott로 배포",
			],
		},
		{
			title: "계정과 동기화",
			description:
				"여러 계정을 안전한 세션으로 관리하고 백그라운드 동기화와 데스크톱 통합을 사용할 수 있습니다.",
			items: [
				"AT Protocol OAuth 2.1 또는 앱 비밀번호로 로그인",
				"세션은 운영체제 키체인에 저장",
				"트레이의 읽지 않은 개수와 백그라운드 동기화",
				"새 글 알림을 위한 데스크톱 알림",
			],
		},
		{
			title: "데이터 이동",
			description: "기존 원고를 가져오고 로컬 데이터를 열린 형식으로 내보낼 수 있습니다.",
			items: [
				"Markdown ZIP 또는 JSON으로 내보내기",
				"Markdown, WordPress WXR, RSS, Atom, WhiteWind 가져오기",
				"라이트, 다크, 시스템 테마",
				"7개 언어 인터페이스 번역",
			],
		},
	],
	openProtocols: {
		heading: "열린 프로토콜 위에",
		description:
			"게시한 글은 작성자의 PDS에 남습니다. Yomi는 AT Protocol을 통해 Standard.site와 Mochott 레코드를 읽고 쓰며, 로컬에는 SQLite에 저장합니다.",
		cta: "GitHub에서 소스 읽기",
	},
	support: {
		heading: "Yomi 후원하기",
	},
	footer: {
		tagline: "Yomi — AT Protocol의 Standard.site를 읽고 쓰기 위한 데스크톱 앱입니다.",
		licensePrefix: "오픈 소스 · ",
		licenseSuffix: "",
	},
	preview: {
		label: "Yomi 리더 화면 미리보기",
		home: "— 팔로우",
		synced: "동기화됨",
		following: "팔로우",
		itemCount: "200개",
		articles: [
			{
				title: "Standard.site를 위한 데스크톱 리더 만들기",
				meta: "yomi.rmc-8.com · 읽는 시간 10분",
			},
			{
				title: "Yomi로 Standard.site에 게시하기",
				meta: "yomi.rmc-8.com · 읽는 시간 6분",
			},
			{ title: "PDS에서 긴 글 읽기", meta: "yomi.rmc-8.com · 읽는 시간 12분" },
		],
		body1:
			"Yomi는 글 목록을 가까이 두고 본문에 창의 나머지 공간을 넓게 씁니다. 작성자의 PDS에서 Standard.site 문서를 읽어 SQLite에 로컬 저장하고 빠르게 검색할 수 있습니다.",
		body2:
			"초안은 작성하는 동안 로컬에 저장되고, 게시할 때 site.standard.document 레코드로 기록됩니다. Mochott 프로필과 글도 지원합니다.",
		mirror: "Mochott 미러링",
	},
};

export default ko;
