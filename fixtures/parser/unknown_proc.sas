/* A proc that is not in the known-options table. Per CONSTRAINTS.md C8 the
   name is recorded, nothing is extracted, and the run continues — but data=
   is conventional enough that missing it silently would be a lineage hole,
   so the diagnostic must say what was skipped. */

proc lifetest data=adam.adtte plots=survival(atrisk) alpha=0.05;
   time aval * cnsr(1);
   strata trt01p;
   ods output survivalplot=work.km_plot_data;
run;

proc phreg data=adam.adtte;
   class trt01p (ref="Placebo");
   model aval * cnsr(1) = trt01p age;
   hazardratio trt01p;
run;

proc mianalyze data=work.mi_estimates;
   modeleffects intercept trt01pn;
run;
