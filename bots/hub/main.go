package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"log/slog"
	"os"
	"os/signal"
	"syscall"
	"time"

	_ "time/tzdata" // зоны для форматирования дат пользователя: в минимальном образе их нет

	"github.com/go-telegram/bot"
	"github.com/redis/go-redis/v9"
	"golang.org/x/sync/errgroup"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/config"
	"github.com/ametas/anime-digest/libs/go/health"
	"github.com/ametas/anime-digest/libs/go/logger"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
	"github.com/ametas/anime-digest/libs/go/spa"
)

func main() {
	healthcheck := flag.Bool("healthcheck", false, "проверить /healthz запущенного процесса и выйти")
	flag.Parse()
	if *healthcheck {
		if err := health.Check(config.Get("HEALTH_ADDR", ":8080")); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	}

	cfg, err := loadConfig()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	log := logger.New("bot-" + cfg.Name)

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	if err := run(ctx, cfg, log); err != nil && !errors.Is(err, context.Canceled) {
		log.Error("bot failed", "err", err)
		os.Exit(1)
	}
	log.Info("bot stopped")
}

func run(ctx context.Context, cfg Config, log *slog.Logger) error {
	api, err := apiclient.NewHub(cfg.APIURL, cfg.ServiceToken)
	if err != nil {
		return fmt.Errorf("api client: %w", err)
	}
	redisOpts, err := redis.ParseURL(cfg.RedisURL)
	if err != nil {
		return fmt.Errorf("parse REDIS_URL: %w", err)
	}
	rdb := redis.NewClient(redisOpts)
	defer rdb.Close()

	h := &Hub{
		api:     api,
		state:   redisState{c: rdb},
		live:    spa.RedisStore{C: rdb, Prefix: "hub:"},
		noRich:  !cfg.RichMessages,
		pending: redisPending{c: rdb},
		mw:      botmw.New(botmw.Config{API: api, BotCode: cfg.Name, Log: log}),
		cfg:     cfg,
		log:     log,
	}
	var extra []bot.Option
	if cfg.TelegramURL != "" {
		extra = append(extra, bot.WithServerURL(cfg.TelegramURL))
	}
	if cfg.TestEnv {
		extra = append(extra, bot.UseTestEnvironment())
		log.Warn("Telegram test environment is on: real accounts and payments will not work")
	}
	tg, err := bot.New(cfg.Token, h.options(extra...)...)
	if err != nil {
		return fmt.Errorf("telegram bot: %w", err)
	}
	h.tg = tg

	host, _ := os.Hostname()
	consumer := &redisconsumer.Consumer{
		Client: rdb,
		Stream: cfg.EventsStream,
		Bot:    cfg.Name,
		Name:   host,
		Handler: func(_ context.Context, ev redisconsumer.Event) error {
			log.Info("event received", "id", ev.ID, "type", ev.Type, "payload", ev.Payload)
			return nil
		},
		Log: log,
	}
	if err := consumer.Ensure(ctx); err != nil {
		return err
	}

	hs := health.New(cfg.HealthAddr)
	g, ctx := errgroup.WithContext(ctx)
	g.Go(func() error { return hs.Run(ctx) })
	g.Go(func() error { tg.Start(ctx); return nil })
	g.Go(func() error { return consumer.Run(ctx) })
	g.Go(func() error { h.registerSelf(ctx, tg); return nil })
	g.Go(func() error { h.runPending(ctx, 30*time.Second); return nil })
	hs.SetReady(true)
	log.Info("hub bot started", "stream", cfg.EventsStream, "group", redisconsumer.Group(cfg.Name), "admins", len(cfg.AdminIDs))
	return g.Wait()
}
