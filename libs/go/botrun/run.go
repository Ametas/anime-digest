package botrun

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

// Runtime — то, что запуск уже собрал и отдаёт боту при сборке.
type Runtime struct {
	Cfg   Common
	Log   *slog.Logger
	API   *apiclient.Hub
	Redis *redis.Client
	// Ctx живёт до сигнала остановки; для фоновой работы, которая не должна обрываться вместе с одним запросом.
	Ctx context.Context
}

// Consumer — дополнительный консьюмер Redis Stream (помимо адресных событий `EVENTS_STREAM`).
type Consumer struct {
	Stream  string
	Handler redisconsumer.Handler
	// Broadcast — записи без адресата: их обрабатывают все экземпляры бота.
	Broadcast bool
}

// App — то, что бот отдаёт запуску: опции Telegram-клиента и обработчики. Все поля, кроме Options, необязательны.
type App struct {
	// Options собирает опции Telegram-клиента (middleware, апдейты, команды). Та же сборка используется в тестах.
	Options func(extra ...bot.Option) []bot.Option
	// Attached вызывается один раз, когда Telegram-клиент создан, до запуска long polling (запомнить клиент, поднять кеши).
	Attached func(tg *bot.Bot)
	// Events обрабатывает адресные события `EVENTS_STREAM`; nil — только лог типа события.
	Events redisconsumer.Handler
	// Extra — дополнительные консьюмеры.
	Extra []Consumer
	// Background — фоновые задачи, живущие вместе с ботом (получают клиент и контекст остановки).
	Background []func(ctx context.Context, tg *bot.Bot)
	// Unlisted — служебный бот: людям его не показываем, поэтому в реестре хаба его нет и регистрироваться он не пытается.
	Unlisted bool
	// OnUsername получает username бота после getMe (для ссылок «открыть бота»).
	OnUsername func(username string)
	// StartInfo — дополнительные поля строки «bot started».
	StartInfo []any
}

// Main — точка входа бота: `-healthcheck`, разбор общих переменных, сигналы, запуск. `build` собирает бота.
func Main(build func(rt *Runtime) (*App, error)) {
	healthcheck := flag.Bool("healthcheck", false, "проверить /healthz запущенного процесса и выйти")
	flag.Parse()
	if *healthcheck {
		if err := health.Check(config.Get("HEALTH_ADDR", ":8080")); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	}

	cfg, err := LoadCommon()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	log := logger.New("bot-" + cfg.Name)

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	if err := Run(ctx, cfg, log, build); err != nil && !errors.Is(err, context.Canceled) {
		log.Error("bot failed", "err", err)
		os.Exit(1)
	}
	log.Info("bot stopped")
}

// Run поднимает бота и блокируется до остановки.
func Run(ctx context.Context, cfg Common, log *slog.Logger, build func(rt *Runtime) (*App, error)) error {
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

	app, err := build(&Runtime{Cfg: cfg, Log: log, API: api, Redis: rdb, Ctx: ctx})
	if err != nil {
		return err
	}

	var extra []bot.Option
	if cfg.TelegramURL != "" {
		extra = append(extra, bot.WithServerURL(cfg.TelegramURL))
	}
	if cfg.TestEnv {
		extra = append(extra, bot.UseTestEnvironment())
		log.Warn("Telegram test environment is on: real accounts and payments will not work")
	}
	tg, err := bot.New(cfg.Token, app.Options(extra...)...)
	if err != nil {
		return fmt.Errorf("telegram bot: %w", err)
	}
	if app.Attached != nil {
		app.Attached(tg)
	}

	host, _ := os.Hostname()
	events := app.Events
	if events == nil {
		events = func(_ context.Context, ev redisconsumer.Event) error {
			log.Info("event received", "id", ev.ID, "type", ev.Type)
			return nil
		}
	}
	consumers := []*redisconsumer.Consumer{{
		Client: rdb, Stream: cfg.EventsStream, Bot: cfg.Name, Name: host, Handler: events, Log: log,
	}}
	for _, c := range app.Extra {
		consumers = append(consumers, &redisconsumer.Consumer{
			Client: rdb, Stream: c.Stream, Bot: cfg.Name, Name: host, Handler: c.Handler, Log: log, Broadcast: c.Broadcast,
		})
	}
	for _, c := range consumers {
		if err := c.Ensure(ctx); err != nil {
			return err
		}
	}

	hs := health.New(cfg.HealthAddr)
	g, gctx := errgroup.WithContext(ctx)
	g.Go(func() error { return hs.Run(gctx) })
	g.Go(func() error { tg.Start(gctx); return nil })
	for _, c := range consumers {
		g.Go(func() error { return c.Run(gctx) })
	}
	if !app.Unlisted {
		g.Go(func() error {
			registerSelf(gctx, log, tg, registerStep, func(ctx context.Context, username string, miniApp bool) error {
				_, err := api.RegisterSelf(ctx, username, miniApp)
				return err
			}, app.OnUsername)
			return nil
		})
	}
	for _, f := range app.Background {
		g.Go(func() error { f(gctx, tg); return nil })
	}
	hs.SetReady(true)
	log.Info("bot started", append([]any{"bot", cfg.Name, "stream", cfg.EventsStream, "group", redisconsumer.Group(cfg.Name)}, app.StartInfo...)...)
	return g.Wait()
}
