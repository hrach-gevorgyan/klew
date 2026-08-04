/*---------------------------------------------------------------------------
  29_figure_km_pfs.sas — Figure 14.2.1, Kaplan-Meier plot of progression-free
  survival.

  Produces : f_14_2_1_km.png
  Reads    : adam.adtte, adam.adsl
  Spec     : SAP section 10.3, shell 14.2.1

  The figure and Table 14.2.1 are produced from the same %km_estimates call so
  the numbers under the plot and the numbers in the table cannot drift. Two
  separate calls with the same arguments would agree today and stop agreeing
  the first time one of them is edited.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_stats.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adtte);

data work.pfs;
   set adam.adtte;
   where PARAMCD = "PFS" and ITTFL = "Y";
run;

%km_estimates(data=work.pfs, time=AVAL, censor=CNSR, by=TRT01PN,
              out=work.km);

/* Numbers at risk, on the same grid the plot is drawn on. Reading them off
   the survival estimates rather than recomputing keeps the two consistent. */
proc sql;
   create table work.atrisk as
      select TRT01PN, TIME, LEFT as NRISK
        from work.km
       where TIME in (0, 28, 56, 84, 112, 140)
       order by TRT01PN, TIME;
quit;

%style_open(dest=png, file=f_14_2_1_km);

%std_titles(title2=%str(Kaplan-Meier Plot of Progression-Free Survival),
            title3=%str(ITT Population),
            pop=ITT Population);

proc sgplot data=work.km noautolegend;
   step x=TIME y=SURVIVAL / group=TRT01PN name="km";
   scatter x=TIME y=CENSORED / group=TRT01PN markerattrs=(symbol=plus);
   xaxis label="Time (days)" values=(0 to 140 by 28);
   yaxis label="Progression-free survival" values=(0 to 1 by 0.2);
   keylegend "km" / position=bottom;
run;

%std_footnotes(extra=%str(Plus signs mark censored observations.));

%style_close(dest=png);
