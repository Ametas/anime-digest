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

	"github.com/go-telegram/bot"
	"github.com/redis/go-redis/v9"
	"golang.org/x/sync/errgroup"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/config"
	"github.com/ametas/anime-digest/libs/go/health"
	"github.com/ametas/anime-digest/libs/go/logger"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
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
	api, err := apiclient.New(cfg.APIURL, cfg.ServiceToken)
	if err != nil {
		return fmt.Errorf("api client: %w", err)
	}
	b := &Bot{api: api, log: log}

	opts := []bot.Option{
		// Не ходим в getMe при создании: контейнер остаётся живым и с токеном-заглушкой,
		// а ошибки Telegram видны в логах long polling.
		bot.WithSkipGetMe(),
		bot.WithErrorsHandler(func(err error) { log.Error("telegram", "err", err) }),
		bot.WithMessageTextHandler("start", bot.MatchTypeCommandStartOnly, b.handleStart),
	}
	if cfg.TelegramURL != "" {
		opts = append(opts, bot.WithServerURL(cfg.TelegramURL))
	}
	tg, err := bot.New(cfg.Token, opts...)
	if err != nil {
		return fmt.Errorf("telegram bot: %w", err)
	}

	redisOpts, err := redis.ParseURL(cfg.RedisURL)
	if err != nil {
		return fmt.Errorf("parse REDIS_URL: %w", err)
	}
	rdb := redis.NewClient(redisOpts)
	defer rdb.Close()

	host, _ := os.Hostname()
	consumer := &redisconsumer.Consumer{
		Client:  rdb,
		Stream:  cfg.EventsStream,
		Bot:     cfg.Name,
		Name:    host,
		Handler: b.handleEvent,
		Log:     log,
	}
	if err := consumer.Ensure(ctx); err != nil {
		return err
	}

	hs := health.New(cfg.HealthAddr)
	g, ctx := errgroup.WithContext(ctx)
	g.Go(func() error { return hs.Run(ctx) })
	g.Go(func() error { tg.Start(ctx); return nil })
	g.Go(func() error { return consumer.Run(ctx) })
	hs.SetReady(true)
	log.Info("bot started", "bot", cfg.Name, "stream", cfg.EventsStream, "group", redisconsumer.Group(cfg.Name))
	return g.Wait()
}
