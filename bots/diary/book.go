package main

import (
	"context"
	"strconv"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// Манга, по которой снято аниме: до какой главы оно дошло и с какой читать дальше. Всё решает API, бот показывает первый источник:
// API ставит вперёд тот, о чьих главах знает.

func bookOf(list *[]apiclient.AnimeSource) *apiclient.AnimeSource {
	if list == nil || len(*list) == 0 {
		return nil
	}
	return &(*list)[0]
}

// fillBook спрашивает первоисточник аниме для карточки, собранной из ответа дневника: в нём его нет, а досмотревшему сезон он нужнее всего.
func (b *Bot) fillBook(ctx context.Context, c *cardData) {
	if c.Media == manga || c.ID <= 0 {
		return
	}
	if card, err := b.api.Title(ctx, c.ID); err == nil && card != nil {
		c.Source, c.Invite = bookOf(card.Title.AdaptedFrom), card.Invite
	}
}

// chapterText — номер главы без лишних нулей: 80, 81.5.
func chapterText(n float64) string { return strconv.FormatFloat(n, 'f', -1, 64) }

// nextPlace — откуда читать дальше, если главы манхвы считают внутри сезонов; пусто — счёт общий, хватит номера главы.
func nextPlace(lang string, cover *apiclient.AnimeCoverage) string {
	if cover == nil || cover.InSeason == nil || cover.InSeason.Next == nil {
		return ""
	}
	next := cover.InSeason.Next
	if next.Chapter <= 1 {
		return i18n.T(lang, "diary.place_season", "season", next.Season)
	}
	return i18n.T(lang, "diary.place_chapter", "season", next.Season, "chapter", chapterText(next.Chapter))
}

// count — необязательное число ответа: поля нет — ноль.
func count(n *int32) int32 {
	if n == nil {
		return 0
	}
	return *n
}

// bookLines — слова маскота, если он зовёт в мангу, и сведения о главах.
func bookLines(lang string, c cardData) []string {
	facts := bookFacts(lang, c)
	if c.Invite == nil {
		return facts
	}
	return append([]string{i18n.T(lang, "diary.mascot_"+string(c.Invite.Mascot)) + ":\n" + c.Invite.Line}, facts...)
}

// bookFacts — строки карточки аниме о главах; пусто, если о них ничего не известно (кнопка на мангу при этом есть).
func bookFacts(lang string, c cardData) []string {
	if c.Source == nil || c.Source.Coverage == nil {
		return nil
	}
	cover, kind := c.Source.Coverage, kindLabel(lang, c.Source.Title.Kind)
	if cover.To == nil {
		if cover.Volume == nil {
			return nil
		}
		return []string{i18n.T(lang, "diary.book_covered_volume", "kind", kind, "volume", *cover.Volume)}
	}
	lines := []string{i18n.T(lang, "diary.book_covered", "kind", kind, "bar", progressBar(int32(*cover.To), cover.Total))}
	if c.Invite != nil {
		return lines // остальное сказал маскот
	}
	if place := nextPlace(lang, cover); place != "" {
		lines = append(lines, i18n.T(lang, "diary.book_next_place", "place", place))
	} else if cover.Next != nil {
		lines = append(lines, i18n.T(lang, "diary.book_next", "chapter", chapterText(*cover.Next)))
	} else {
		lines = append(lines, i18n.T(lang, "diary.book_whole"))
	}
	if cover.Differs {
		lines = append(lines, i18n.T(lang, "diary.book_differs"))
	}
	return lines
}

// appendBook добавляет кнопку, которая открывает карточку манги (возврат — на эту карточку), а пока зовёт маскот — ответы ему.
func appendBook(lang string, rows [][]Button, c cardData, back string) [][]Button {
	if c.Source == nil || c.ID <= 0 {
		return rows
	}
	if c.Invite != nil {
		return append(rows, inviteRows(lang, c, back)...)
	}
	kind := kindLabel(lang, c.Source.Title.Kind)
	text := i18n.T(lang, "diary.btn_book", "kind", kind)
	if place := nextPlace(lang, c.Source.Coverage); place != "" {
		text = i18n.T(lang, "diary.btn_book_place", "kind", kind, "place", place)
	} else if cover := c.Source.Coverage; cover != nil && cover.Next != nil {
		text = i18n.T(lang, "diary.btn_book_from", "kind", kind, "chapter", chapterText(*cover.Next))
	}
	return append(rows, row(btn(text, actTitle, strconv.FormatInt(c.Source.Title.Id, 10), backCard(c.ID))))
}

// inviteRows — ответы маскоту. Аниме разошлось с мангой или глава неизвестна — главной становится кнопка «с начала».
func inviteRows(lang string, c cardData, back string) [][]Button {
	answer := func(key, code string, args ...any) Button {
		return btn(i18n.T(lang, key, args...), actInvite, strconv.FormatInt(c.ID, 10), code, back)
	}
	later := answer("diary.invite_later", "l")
	place := ""
	if c.Source != nil {
		place = nextPlace(lang, c.Source.Coverage)
	}
	switch next := c.Invite.Next; {
	case next == nil:
		return [][]Button{row(answer("diary.invite_add", "s")), row(later)}
	case place != "" && c.Invite.FromStart:
		return [][]Button{row(answer("diary.invite_from_start", "s")), row(answer("diary.invite_anyway_place", "c", "place", place)), row(later)}
	case place != "":
		return [][]Button{row(answer("diary.invite_continue_place", "c", "place", place)), row(answer("diary.invite_start", "s"), later)}
	case c.Invite.FromStart:
		return [][]Button{row(answer("diary.invite_from_start", "s")), row(answer("diary.invite_anyway", "c", "chapter", chapterText(*next)), later)}
	default:
		return [][]Button{row(answer("diary.invite_continue", "c", "chapter", chapterText(*next))), row(answer("diary.invite_start", "s"), later)}
	}
}

var inviteCodes = map[string]apiclient.InviteAnswer{"c": apiclient.InviteAnswerContinue, "s": apiclient.InviteAnswerStart, "l": apiclient.InviteAnswerLater}

// answerInvite передаёт ответ маскоту. Согласились — открывается карточка манги с его словами, отказались — та же карточка аниме.
func (b *Bot) answerInvite(ctx context.Context, s *botmw.Session, cur msgRef, animeID int64, code, back string) string {
	answer, ok := inviteCodes[code]
	if animeID == 0 || !ok {
		return staleToast(s)
	}
	res, err := b.api.AnswerMangaInvite(ctx, animeID, answer)
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	if res.Entry == nil {
		if toast := b.showCard(ctx, s, cur, animeID, back, cardOpts{}); toast != "" {
			return toast
		}
		return i18n.T(s.Lang, "diary.invite_put_off")
	}
	say := ""
	if res.Line != nil && res.Mascot != nil {
		say = i18n.T(s.Lang, "diary.mascot_"+string(*res.Mascot)) + ":\n" + *res.Line
	}
	c := cardFromEntry(res.Entry)
	// сам ответ — действие, а экран теперь другой: «Назад» с манги ведёт на карточку аниме
	b.navEnter(ctx, s, cbData(actTitle, strconv.FormatInt(c.ID, 10), backCard(animeID)))
	b.fillCardExtras(ctx, &c)
	b.render(ctx, s, cur, cardView(s.Lang, c, backCard(animeID), cardOpts{Say: say}))
	return ""
}

// appendKnown — кнопка манги «главы 1–80 прочитаны»: пока её не нажали, знакомые по аниме главы в статистику не входят.
func appendKnown(lang string, rows [][]Button, c cardData, id, back string) [][]Button {
	if c.Known <= 0 {
		return rows
	}
	return append(rows, row(btn(i18n.T(lang, "diary.btn_known_read", "last", c.Known), actKnownRead, id, back)))
}

func (b *Bot) markKnownRead(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return staleToast(s)
	}
	e, err := b.api.MarkKnownRead(ctx, id)
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	b.render(ctx, s, cur, b.entryView(ctx, s, e, back))
	return i18n.T(s.Lang, "diary.known_read_done")
}
