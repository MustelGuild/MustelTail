// Adaptador fino do OpenCode (V1 e V2) delegando lógica de configuração e instruções ao CLI Rust `musteltail`.

import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const { parseCommandFile, parseSkillFile } = require('./musteltail-frontmatter.cjs');

const RUNTIME_MODES = new Set(['off', 'lite', 'full', 'ultra']);
const statePath = path.join(
  process.env.XDG_CONFIG_HOME || path.join(os.homedir(), '.config'),
  'opencode',
  '.musteltail-active',
);

function normalizeMode(raw) {
  const m = String(raw || '').trim().toLowerCase();
  return RUNTIME_MODES.has(m) ? m : null;
}

function runCli(args) {
  return execFileSync('musteltail', args, {
    encoding: 'utf8',
    timeout: 5000,
    stdio: ['ignore', 'pipe', 'pipe'],
    env: { ...process.env, MUSTELTAIL_PLUGIN_ROOT: path.resolve(__dirname, '../..') },
  }).trim();
}

function getDefaultMode() {
  try {
    return normalizeMode(runCli(['mode-tracker', '--get-default'])) || 'full';
  } catch {
    return normalizeMode(process.env.MUSTELTAIL_DEFAULT_MODE) || 'full';
  }
}

function getInstructions(mode) {
  try {
    return runCli(['activate', '--print-mode', mode]);
  } catch {
    const fallback = path.resolve(__dirname, '../../AGENTS.md');
    try {
      return `MUSTELTAIL MODE ACTIVE — level: ${mode}\n\n` + fs.readFileSync(fallback, 'utf8');
    } catch {
      return `MUSTELTAIL MODE ACTIVE — level: ${mode}`;
    }
  }
}

function readMode() {
  try {
    return normalizeMode(fs.readFileSync(statePath, 'utf8')) || getDefaultMode();
  } catch {
    return getDefaultMode();
  }
}

function writeMode(mode) {
  fs.mkdirSync(path.dirname(statePath), { recursive: true });
  const tmp = `${statePath}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, mode, { encoding: 'utf8', mode: 0o600 });
  fs.renameSync(tmp, statePath);
}

function persistMode(args) {
  const wanted = String(args == null ? '' : args).trim();
  const [first, second] = wanted.toLowerCase().split(/\s+/);
  if (first === 'default') {
    const target = normalizeMode(second);
    if (!target) return;
    try {
      const saved = runCli(['mode-tracker', '--set-default', target]);
      if (saved) console.log('musteltail default ' + saved);
    } catch (err) {
      console.error('musteltail default not saved:', err.message);
    }
    return;
  }
  if (!wanted && readMode() !== 'off') return;
  const mode = wanted ? normalizeMode(wanted) : (getDefaultMode() === 'off' ? 'full' : getDefaultMode());
  if (!mode) return;
  writeMode(mode);
  console.log('musteltail ' + mode);
}

function readCommands() {
  const dir = path.join(__dirname, '..', 'command');
  try {
    return fs.readdirSync(dir)
      .filter((file) => file.endsWith('.md'))
      .map((file) => {
        const parsed = parseCommandFile(path.join(dir, file));
        return parsed && { name: path.basename(file, '.md'), ...parsed };
      })
      .filter(Boolean);
  } catch {
    return [];
  }
}

function readSkills() {
  const dir = path.resolve(__dirname, '../../skills');
  try {
    return fs.readdirSync(dir, { withFileTypes: true })
      .filter((entry) => entry.isDirectory())
      .map((entry) => {
        const file = path.join(dir, entry.name, 'SKILL.md');
        const parsed = parseSkillFile(file);
        return parsed && {
          id: entry.name,
          name: parsed.name || entry.name,
          description: parsed.description,
          path: file,
          content: parsed.body,
        };
      })
      .filter(Boolean);
  } catch {
    return [];
  }
}

function withArguments(template, input) {
  const text = String(input == null ? '' : input);
  if (template.includes('$ARGUMENTS')) return template.replaceAll('$ARGUMENTS', text);
  return text.trim() ? template + '\n\n' + text.trim() : template;
}

export default {
  id: 'musteltail',

  async setup(ctx) {
    const commands = readCommands();
    const skills = readSkills();

    await ctx.skill.transform((editor) => {
      for (const skill of skills) editor.add(skill);
    });

    await ctx.command.transform((editor) => {
      for (const command of commands) {
        editor.add({
          name: command.name,
          description: command.description,
          execute: async ({ sessionID, prompt, delivery }) => {
            if (command.name === 'musteltail') persistMode(prompt.text);
            const withoutMentions = (items) => items?.map(({ mention, ...item }) => item);
            await ctx.session.prompt({
              ...prompt,
              sessionID,
              text: withArguments(command.template, prompt.text),
              files: withoutMentions(prompt.files),
              agents: withoutMentions(prompt.agents),
              skills: withoutMentions(prompt.skills),
              delivery,
            });
          },
        });
      }
    });

    const addRuleset = (event) => {
      const mode = readMode();
      if (mode === 'off') return;
      event.system.push({ type: 'text', text: getInstructions(mode) });
    };
    await ctx.session.hook('context', addRuleset);
    await ctx.session.hook('compaction', addRuleset);
  },

  async server({ client } = {}) {
    const log = (level, message) => {
      try { client?.app?.log({ body: { service: 'musteltail', level, message } }); } catch {}
    };

    return {
      config: async (config) => {
        if (!config.command) config.command = {};
        for (const command of readCommands()) {
          config.command[command.name] = { description: command.description, template: command.template };
        }
        config.skills = config.skills || {};
        config.skills.paths = config.skills.paths || [];
        const skillsDir = path.resolve(__dirname, '../../skills');
        if (!config.skills.paths.includes(skillsDir)) {
          config.skills.paths.push(skillsDir);
        }
      },

      'experimental.chat.system.transform': async (_input, output) => {
        const mode = readMode();
        if (mode === 'off') return;
        const instructions = getInstructions(mode);
        if (output.system.length > 0) {
          output.system[output.system.length - 1] += '\n\n' + instructions;
        } else {
          output.system.push(instructions);
        }
      },

      'command.execute.before': async (input) => {
        if (!input || input.command !== 'musteltail') return;
        persistMode(input.arguments);
        log('info', 'musteltail ' + readMode());
      },
    };
  },
};
