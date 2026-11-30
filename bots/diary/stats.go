package main

import (
	"context"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
)

func validStatsPeriod(p string) bool { return p == "a" || p == "y" || p == "m" }

func validStatsSection(s string) bool { return s == "o" || s == "r" || s == "g" || s == "d" }

func (b *Bot) showStats(ctx context.Context, s *botmw.Session, cur msgRef, period, section string) {
	p := apiclient.All
	switch period {
	case "y":
		p = apiclient.Year
	case "m":
		p = apiclient.Month
	}
	st, err := b.api.DiaryStats(ctx, p)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, statsView(s.Lang, st, section))
}
