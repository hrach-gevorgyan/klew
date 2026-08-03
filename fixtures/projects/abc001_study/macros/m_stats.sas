/*---------------------------------------------------------------------------
  m_stats.sas — summary statistics helpers.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

/* Descriptive statistics in the layout every table in this study uses. */
%macro desc_stats(data=, var=, by=, out=);
   proc means data=&data noprint nway;
      class &by;
      var &var;
      output out=&out(drop=_type_ _freq_)
             n=n mean=mean std=std median=median min=min max=max q1=q1 q3=q3;
   run;

   data &out;
      set &out;
      length c_n c_mean c_median c_range c_q $24;
      c_n      = put(n, best.);
      c_mean   = cats(put(mean, 8.2), " (", put(std, 8.3), ")");
      c_median = put(median, 8.2);
      c_range  = cats(put(min, 8.1), ", ", put(max, 8.1));
      c_q      = cats(put(q1, 8.2), ", ", put(q3, 8.2));
   run;
%mend desc_stats;

/* Counts and percentages for a categorical variable against a denominator. */
%macro cat_counts(data=, var=, by=, denom=, out=);
   proc freq data=&data noprint;
      tables &by * &var / out=&out(drop=percent);
   run;

   proc sql;
      create table &out as
         select a.*, b.N as BIGN
           from &out as a
           left join &denom as b
             on a.&by = b.&by;
   quit;
%mend cat_counts;

/* Chi-square or Fisher's exact, chosen by expected cell count per SAP 5.3. */
%macro cat_test(data=, var=, by=, out=);
   proc freq data=&data noprint;
      tables &by * &var / chisq fisher;
      output out=&out chisq fisher;
   run;
%mend cat_test;

/* Kaplan-Meier estimates and the log-rank test for time-to-event endpoints. */
%macro km_estimates(data=, time=, censor=, by=, out=);
   proc lifetest data=&data method=km conftype=loglog notable;
      time &time * &censor(1);
      strata &by;
      ods output Quartiles=&out.__q HomTests=&out.__lr;
   run;

   data &out;
      merge &out.__q &out.__lr;
      by _all_;
   run;
%mend km_estimates;

/* Cox proportional hazards, stratified per the randomisation factors. */
%macro cox_model(data=, time=, censor=, trt=, covars=, strata=, out=);
   proc phreg data=&data;
      class &trt &covars / param=ref;
      model &time * &censor(1) = &trt &covars / risklimits ties=efron;
      %if %length(&strata) %then %do;
         strata &strata;
      %end;
      ods output ParameterEstimates=&out;
   run;
%mend cox_model;

/* Change-from-baseline ANCOVA, the workhorse of every vital-signs table. */
%macro ancova(data=, dep=, trt=, base=, out=);
   proc mixed data=&data;
      class &trt;
      model &dep = &trt &base / solution;
      lsmeans &trt / diff cl;
      ods output LSMeans=&out.__ls Diffs=&out.__df;
   run;

   data &out;
      set &out.__ls &out.__df;
   run;
%mend ancova;
