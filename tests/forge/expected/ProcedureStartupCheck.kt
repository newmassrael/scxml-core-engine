// SCE-MAP: procedure_startup_check:2 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="procedure")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// Event-driven state machine using ProcedureStateMachine.
// Supports <onentry>/<send>, event-driven <transition>, <assign>, <donedata>.
// Pure decision trees (no events/sends) execute via Event.NONE transitions.

package com.sce.generated.procedure_startup_check

import com.sce.forge.runtime.procedure.*

// ── State and Event enums ───────────────────────────────────────

enum class State {
    CheckVoltage,
    CheckTemp,
    Success,
    FailVoltage,
    FailOvertemp
}

enum class Event {
    NONE,
    ErrorExecution,
    Fail,
    Ok
}

// ── Generated procedure state machine ───────────────────────────

class ProcedureStartupCheck : ProcedureStateMachine<State, Event>() {
    private var vVoltage: Float = 0.0f
    private var vTemperature: Float = 0.0f

    fun setVoltage(value: Float) {
        this.vVoltage = value
    }

    fun setTemperature(value: Float) {
        this.vTemperature = value
    }

    override val noneEvent = Event.NONE

    override fun initialState() = State.CheckVoltage

    override fun isFinal(state: State) = state in FINAL_STATES

    override fun finalStateName(state: State) = when (state) {
        State.Success -> "success"
        State.FailVoltage -> "fail_voltage"
        State.FailOvertemp -> "fail_overtemp"
        else -> ""
    }

    override fun executeEntryActions(state: State): Pair<Event, String> {
        when (state) {
            else -> {}
        }
        return Pair(Event.NONE, "")
    }

    override fun processTransition(state: State, event: Event): Triple<State, Int, Boolean>? {
        when (state) {
            State.CheckVoltage -> {
                if (event == Event.NONE) {
                    if (vVoltage >= 11.5f && vVoltage <= 14.5f) return Triple(State.CheckTemp, 0, false)
                }
                if (event == Event.NONE) {
                    return Triple(State.FailVoltage, 1, false)
                }
            }
            State.CheckTemp -> {
                if (event == Event.NONE) {
                    if (vTemperature < 80.0f) return Triple(State.Success, 0, false)
                }
                if (event == Event.NONE) {
                    return Triple(State.FailOvertemp, 1, false)
                }
            }
            else -> {}
        }
        return null
    }

    // Returns null for normal flow; a non-null Event signals that an
    // assign-time bytes-cap check raised an internal event that the
    // shared runToCompletion loop re-pumps through processTransition.
    override fun executeTransitionActions(source: State, trIndex: Int): Event? {
        return null
    }

    companion object {
        private val FINAL_STATES = setOf(State.Success, State.FailVoltage, State.FailOvertemp)
    }
}

// ── Convenience wrapper function ────────────────────────────────

fun execute(
    handler: ProcedureServiceHandler,
    voltage: Float,
    temperature: Float): ProcedureRunResult {
    val sm = ProcedureStartupCheck()
    sm.setServiceHandler(handler)
    sm.setVoltage(voltage)
    sm.setTemperature(temperature)
    return sm.runToCompletion()
}
