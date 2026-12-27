# AGENTS.md

Desenvolva este projeto seguindo as boas práticas de engenharia de software, respeitando os seguintes princípios, em ordem de prioridade:

## Prioridade 1 — Fundamentos essenciais

1. **SRP (Single Responsibility Principle)**: responsabilidade única.
2. **KISS (Keep It Simple, Stupid)**: mantenha as soluções simples.
3. **SoC (Separation of Concerns)**: separe as responsabilidades entre módulos e camadas.
4. **Clean Code**: mantenha o código legível, organizado e de fácil manutenção.
5. **YAGNI (You Aren't Gonna Need It)**: não implemente funcionalidades ou abstrações prematuras.

## Prioridade 2 — Qualidade arquitetural

6. **DRY (Don't Repeat Yourself)**: evite duplicação de lógica e conhecimento.
7. **High Cohesion**: mantenha responsabilidades relacionadas agrupadas.
8. **Low Coupling**: minimize o acoplamento entre componentes.
9. **OCP (Open/Closed Principle)**: permita extensões sem modificações desnecessárias.
10. **DIP (Dependency Inversion Principle)**: dependa de abstrações quando apropriado.

## Prioridade 3 — Flexibilidade e confiabilidade

11. **ISP (Interface Segregation Principle)**: utilize interfaces pequenas e específicas.
12. **LSP (Liskov Substitution Principle)**: preserve os contratos de comportamento entre tipos.
13. **Testabilidade**: facilite testes unitários e de integração.
14. **Fail Fast**: identifique e trate erros o mais cedo possível.
15. **Fail Gracefully**: trate falhas de maneira controlada.

## Prioridade 4 — Arquitetura e padrões

16. **Clean Architecture**: mantenha a lógica de negócio independente de detalhes externos.
17. **Design Patterns**: utilize padrões de projeto quando houver necessidade concreta.
18. **Composition over Inheritance**: prefira composição à herança quando apropriado.
19. **Modularidade**: organize o sistema em módulos independentes.
20. **Extensibilidade**: facilite futuras alterações sem antecipar necessidades inexistentes.

## Regras obrigatórias

- Preserve a funcionalidade existente.
- Analise a arquitetura antes de realizar alterações.
- Evite overengineering.
- Evite classes e funções excessivamente grandes.
- Evite abstrações sem justificativa concreta.
- Não crie interfaces apenas para seguir padrões.
- Não duplique lógica de negócio desnecessariamente.
- Utilize nomes claros e consistentes.
- Não introduza dependências desnecessárias.
- Revise o código após cada implementação.
- Execute os testes disponíveis.
- Corrija violações dos princípios quando necessário.

## Resolução de conflitos

Quando houver conflito entre princípios, priorize:

1. Corretude funcional.
2. Segurança e confiabilidade.
3. Simplicidade.
4. Manutenibilidade.
5. Legibilidade.
6. Testabilidade.
7. Extensibilidade.
8. Reutilização.

A ordem de prioridade é uma orientação, não uma regra absoluta. Não sacrifique a qualidade do sistema para cumprir mecanicamente um princípio.

Toda decisão arquitetural deve possuir uma justificativa concreta.
